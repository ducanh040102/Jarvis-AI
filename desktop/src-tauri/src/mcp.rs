use crate::{chat::Outcome, dpapi, read_json, write_json};
use eventsource_stream::Eventsource;
use futures_util::StreamExt;
use reqwest::{Client, Url};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    path::Path,
    process::Stdio,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout, Command},
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MCP_PROTOCOL_VERSION: &str = "2024-11-05";
const MAX_TOOL_OUTPUT_CHARS: usize = 16_000;

#[derive(Clone, Serialize, Deserialize)]
pub struct McpServerEntry {
    pub id: String,
    pub name: String,
    /// "stdio" | "http"
    pub transport: String,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub cwd: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub encrypted_env: BTreeMap<String, Vec<u8>>,
    #[serde(default)]
    pub encrypted_headers: BTreeMap<String, Vec<u8>>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct McpStoreFile {
    pub version: u8,
    pub servers: Vec<McpServerEntry>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct McpTool {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

#[derive(Clone, Serialize)]
pub struct McpServerView {
    pub id: String,
    pub name: String,
    pub transport: String,
    pub command: String,
    pub args: Vec<String>,
    pub cwd: String,
    pub url: String,
    pub env_keys: Vec<String>,
    pub header_keys: Vec<String>,
    pub tool_count: Option<usize>,
    pub tools: Vec<String>,
    pub last_error: Option<String>,
}

#[derive(Clone, Deserialize)]
#[serde(default)]
pub struct McpServerInput {
    pub id: String,
    pub name: String,
    pub transport: String,
    pub command: String,
    pub args: Vec<String>,
    pub cwd: String,
    pub url: String,
    /// Plaintext key=value pairs provided when creating/updating.
    /// Existing keys omitted here are kept if `keep_existing_secrets` is true.
    pub env: BTreeMap<String, String>,
    pub headers: BTreeMap<String, String>,
    pub keep_existing_secrets: bool,
}

impl Default for McpServerInput {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            transport: "stdio".into(),
            command: String::new(),
            args: Vec::new(),
            cwd: String::new(),
            url: String::new(),
            env: BTreeMap::new(),
            headers: BTreeMap::new(),
            keep_existing_secrets: true,
        }
    }
}

pub fn sanitize_id(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_underscore = false;
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' {
            out.push(ch.to_ascii_lowercase());
            prev_underscore = false;
        } else if !prev_underscore && !out.is_empty() {
            out.push('_');
            prev_underscore = true;
        }
        if out.len() >= 40 {
            break;
        }
    }
    out.trim_matches('_').trim_matches('-').to_owned()
}

fn sanitize_fn_segment(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "tool".into()
    } else {
        trimmed.to_owned()
    }
}

/// Builds a valid OpenAI function name `mcp__<server_id>__<tool_name>` (<= 64 chars, `[a-zA-Z0-9_-]`).
pub fn build_namespaced_tool_name(server_id: &str, tool_name: &str) -> String {
    let s = sanitize_fn_segment(server_id);
    let t = sanitize_fn_segment(tool_name);
    let candidate = format!("mcp__{s}__{t}");
    if candidate.len() <= 64 {
        return candidate;
    }
    let mut hasher = Sha256::new();
    hasher.update(server_id.as_bytes());
    hasher.update(b"\0");
    hasher.update(tool_name.as_bytes());
    let digest = hasher.finalize();
    let hex_suffix = format!(
        "{:02x}{:02x}{:02x}{:02x}",
        digest[0], digest[1], digest[2], digest[3]
    );
    // 64 - 1 ('_') - 8 (hex) = 55 chars prefix
    let prefix = &candidate[..55];
    format!("{prefix}_{hex_suffix}")
}

pub fn validate_mcp_url(input: &str) -> Outcome<Url> {
    let url = Url::parse(input.trim()).map_err(|_| "URL MCP server không hợp lệ.")?;
    let host = url.host_str().unwrap_or_default();
    let is_loopback = matches!(host, "127.0.0.1" | "localhost" | "::1");
    let scheme_ok = url.scheme() == "https" || (url.scheme() == "http" && is_loopback);
    if !scheme_ok || host.is_empty() || !url.username().is_empty() || url.password().is_some() {
        return Err("URL MCP cần dùng HTTPS (hoặc HTTP localhost) và không chứa mật khẩu trong URL.".into());
    }
    Ok(url)
}

fn encrypt_map(plain: &BTreeMap<String, String>) -> Outcome<BTreeMap<String, Vec<u8>>> {
    let mut out = BTreeMap::new();
    for (k, v) in plain {
        let key = k.trim();
        if key.is_empty() || key.len() > 128 {
            continue;
        }
        out.insert(key.to_owned(), dpapi(v.as_bytes(), true)?);
    }
    Ok(out)
}

fn decrypt_map(enc: &BTreeMap<String, Vec<u8>>) -> Outcome<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    for (k, bytes) in enc {
        let plain = String::from_utf8(dpapi(bytes, false)?)
            .map_err(|_| format!("Không giải mã được khóa bí mật '{k}' bằng Windows DPAPI."))?;
        out.insert(k.clone(), plain);
    }
    Ok(out)
}

fn normalize_input_schema(raw: &Value) -> Value {
    if let Some(obj) = raw.as_object() {
        let mut clean = obj.clone();
        if !clean.contains_key("type") {
            clean.insert("type".into(), json!("object"));
        }
        if clean.get("type").and_then(Value::as_str) == Some("object")
            && !clean.contains_key("properties")
        {
            clean.insert("properties".into(), json!({}));
        }
        clean.remove("$schema");
        Value::Object(clean)
    } else {
        json!({"type": "object", "properties": {}})
    }
}

// ── Stdio JSON-RPC Transport ─────────────────────────────────────────────────

struct StdioSession {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next_id: AtomicU64,
}

impl StdioSession {
    async fn connect(entry: &McpServerEntry) -> Outcome<Self> {
        let cmd_trimmed = entry.command.trim();
        if cmd_trimmed.is_empty() {
            return Err(format!("MCP server '{}' thiếu lệnh khởi chạy.", entry.name));
        }
        let envs = decrypt_map(&entry.encrypted_env)?;
        let child = spawn_mcp_process(cmd_trimmed, &entry.args, &entry.cwd, &envs)?;
        let mut child = child;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Không mở được stdin của tiến trình MCP.".to_owned())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Không mở được stdout của tiến trình MCP.".to_owned())?;

        let mut session = Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
            next_id: AtomicU64::new(1),
        };
        session.initialize().await?;
        Ok(session)
    }

    async fn initialize(&mut self) -> Outcome<()> {
        let init_params = json!({
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": {
                "name": "jarvis-desktop",
                "version": "0.5.0"
            }
        });
        let _ = tokio::time::timeout(
            Duration::from_secs(20),
            self.request("initialize", Some(init_params)),
        )
        .await
        .map_err(|_| "Quá thời gian chờ (20s) khi khởi tạo MCP stdio server.".to_owned())??;

        self.notify("notifications/initialized", None).await?;
        Ok(())
    }

    async fn notify(&mut self, method: &str, params: Option<Value>) -> Outcome<()> {
        let mut msg = json!({
            "jsonrpc": "2.0",
            "method": method,
        });
        if let Some(p) = params {
            msg["params"] = p;
        }
        let mut raw = serde_json::to_vec(&msg).map_err(|e| e.to_string())?;
        raw.push(b'\n');
        self.stdin
            .write_all(&raw)
            .await
            .map_err(|e| format!("Lỗi ghi dữ liệu tới MCP server: {e}"))?;
        self.stdin
            .flush()
            .await
            .map_err(|e| format!("Lỗi flush dữ liệu tới MCP server: {e}"))
    }

    async fn request(&mut self, method: &str, params: Option<Value>) -> Outcome<Value> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let mut msg = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
        });
        if let Some(p) = params {
            msg["params"] = p;
        }
        let mut raw = serde_json::to_vec(&msg).map_err(|e| e.to_string())?;
        raw.push(b'\n');
        self.stdin
            .write_all(&raw)
            .await
            .map_err(|e| format!("Tiến trình MCP đã đóng kết nối: {e}"))?;
        self.stdin
            .flush()
            .await
            .map_err(|e| format!("Lỗi flush tới tiến trình MCP: {e}"))?;

        loop {
            let incoming = read_stdio_jsonrpc_message(&mut self.stdout).await?;
            // Respond to server-initiated ping if any so connection stays alive
            if incoming.get("method").and_then(Value::as_str) == Some("ping")
                && incoming.get("id").is_some()
            {
                let pong = json!({
                    "jsonrpc": "2.0",
                    "id": incoming["id"],
                    "result": {}
                });
                let mut bytes = serde_json::to_vec(&pong).unwrap_or_default();
                bytes.push(b'\n');
                let _ = self.stdin.write_all(&bytes).await;
                let _ = self.stdin.flush().await;
                continue;
            }
            let resp_id = incoming.get("id").and_then(|v| {
                v.as_u64()
                    .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
            });
            if resp_id != Some(id) {
                // Notification or log message; ignore and keep reading
                continue;
            }
            if let Some(err) = incoming.get("error") {
                let msg = err["message"]
                    .as_str()
                    .unwrap_or("MCP server trả về lỗi JSON-RPC.");
                return Err(format!("MCP lỗi: {msg}"));
            }
            return Ok(incoming.get("result").cloned().unwrap_or(Value::Null));
        }
    }

    fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

fn spawn_mcp_process(
    cmd_str: &str,
    args: &[String],
    cwd: &str,
    envs: &BTreeMap<String, String>,
) -> Outcome<Child> {
    let build_cmd = |program: &str, prog_args: &[String]| -> Command {
        let mut c = Command::new(program);
        c.args(prog_args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .creation_flags(CREATE_NO_WINDOW);
        if !cwd.trim().is_empty() {
            c.current_dir(cwd.trim());
        }
        for (k, v) in envs {
            c.env(k, v);
        }
        c
    };

    // On Windows, shims like npx, npm, pnpm, yarn, uvx are often `.cmd` scripts.
    let lower = cmd_str.to_ascii_lowercase();
    let needs_cmd_try = !lower.ends_with(".exe")
        && !lower.ends_with(".cmd")
        && !lower.ends_with(".bat")
        && matches!(
            lower.as_str(),
            "npx" | "npm" | "pnpm" | "yarn" | "bunx" | "uvx"
        );

    if needs_cmd_try {
        let cmd_shim = format!("{cmd_str}.cmd");
        if let Ok(child) = build_cmd(&cmd_shim, args).spawn() {
            return Ok(child);
        }
    }

    match build_cmd(cmd_str, args).spawn() {
        Ok(child) => Ok(child),
        Err(first_err) => {
            if !lower.ends_with(".exe") && !lower.ends_with(".cmd") {
                let cmd_shim = format!("{cmd_str}.cmd");
                if let Ok(child) = build_cmd(&cmd_shim, args).spawn() {
                    return Ok(child);
                }
            }
            Err(format!(
                "Không khởi chạy được lệnh MCP '{cmd_str}': {first_err}"
            ))
        }
    }
}

/// Reads a single JSON-RPC message from stdout, supporting both newline-delimited JSON
/// (MCP 2024-11-05+ standard) and `Content-Length:` header framing.
pub async fn read_stdio_jsonrpc_message<R: AsyncBufReadExt + Unpin>(
    reader: &mut R,
) -> Outcome<Value> {
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader
            .read_line(&mut line)
            .await
            .map_err(|e| format!("Lỗi đọc phản hồi MCP stdio: {e}"))?;
        if n == 0 {
            return Err("Tiến trình MCP đã kết thúc bất ngờ (EOF).".into());
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed
            .strip_prefix("Content-Length:")
            .or_else(|| trimmed.strip_prefix("content-length:"))
        {
            let len: usize = rest
                .trim()
                .parse()
                .map_err(|_| "Header Content-Length của MCP không hợp lệ.".to_owned())?;
            if len > 16 * 1024 * 1024 {
                return Err("Phản hồi MCP vượt quá giới hạn 16 MB.".into());
            }
            // Consume remaining headers until blank line
            loop {
                line.clear();
                let h = reader
                    .read_line(&mut line)
                    .await
                    .map_err(|e| e.to_string())?;
                if h == 0 || line.trim().is_empty() {
                    break;
                }
            }
            let mut body = vec![0u8; len];
            reader
                .read_exact(&mut body)
                .await
                .map_err(|e| format!("Lỗi đọc body MCP: {e}"))?;
            return serde_json::from_slice(&body)
                .map_err(|e| format!("Dữ liệu JSON-RPC từ MCP không hợp lệ: {e}"));
        }
        if trimmed.starts_with('{') {
            return serde_json::from_str(trimmed)
                .map_err(|e| format!("Dòng JSON-RPC từ MCP không hợp lệ: {e}"));
        }
        // Ignore non-JSON banner lines printed by npx/uvx on stdout before JSON-RPC starts
    }
}

// ── Streamable HTTP / SSE Transport ──────────────────────────────────────────

struct HttpSession {
    url: Url,
    headers: BTreeMap<String, String>,
    session_id: Option<String>,
    next_id: AtomicU64,
}

impl HttpSession {
    async fn connect(client: &Client, entry: &McpServerEntry) -> Outcome<Self> {
        let url = validate_mcp_url(&entry.url)?;
        let headers = decrypt_map(&entry.encrypted_headers)?;
        let mut session = Self {
            url,
            headers,
            session_id: None,
            next_id: AtomicU64::new(1),
        };
        let init_params = json!({
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": {
                "name": "jarvis-desktop",
                "version": "0.5.0"
            }
        });
        session
            .request(client, "initialize", Some(init_params), Duration::from_secs(20))
            .await?;
        let _ = session
            .notify(client, "notifications/initialized", None)
            .await;
        Ok(session)
    }

    async fn notify(
        &self,
        client: &Client,
        method: &str,
        params: Option<Value>,
    ) -> Outcome<()> {
        let mut msg = json!({
            "jsonrpc": "2.0",
            "method": method,
        });
        if let Some(p) = params {
            msg["params"] = p;
        }
        let mut req = client
            .post(self.url.clone())
            .header("Accept", "application/json, text/event-stream")
            .header("Content-Type", "application/json")
            .timeout(Duration::from_secs(10))
            .json(&msg);
        if let Some(ref sid) = self.session_id {
            req = req.header("Mcp-Session-Id", sid);
        }
        for (k, v) in &self.headers {
            req = req.header(k, v);
        }
        let _ = req.send().await;
        Ok(())
    }

    async fn request(
        &mut self,
        client: &Client,
        method: &str,
        params: Option<Value>,
        timeout: Duration,
    ) -> Outcome<Value> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let mut msg = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
        });
        if let Some(p) = params {
            msg["params"] = p;
        }
        let mut req = client
            .post(self.url.clone())
            .header("Accept", "application/json, text/event-stream")
            .header("Content-Type", "application/json")
            .timeout(timeout)
            .json(&msg);
        if let Some(ref sid) = self.session_id {
            req = req.header("Mcp-Session-Id", sid);
        }
        for (k, v) in &self.headers {
            req = req.header(k, v);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| format!("Không kết nối được MCP HTTP '{}': {e}", self.url))?;
        if !resp.status().is_success() {
            return Err(format!(
                "MCP HTTP server trả mã lỗi {}.",
                resp.status().as_u16()
            ));
        }
        if let Some(sid) = resp
            .headers()
            .get("mcp-session-id")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            self.session_id = Some(sid.to_owned());
        }
        let content_type = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();

        if content_type.contains("text/event-stream") {
            let mut stream = resp.bytes_stream().eventsource();
            while let Some(evt) = stream.next().await {
                let evt = evt.map_err(|e| format!("Lỗi đọc luồng SSE từ MCP server: {e}"))?;
                let data = evt.data.trim();
                if data.is_empty() || data == "[DONE]" {
                    continue;
                }
                let Ok(parsed) = serde_json::from_str::<Value>(data) else {
                    continue;
                };
                if let Some(result) = extract_jsonrpc_response(&parsed, id)? {
                    return Ok(result);
                }
            }
            Err("Luồng SSE kết thúc trước khi nhận được phản hồi JSON-RPC.".into())
        } else {
            let text = resp
                .text()
                .await
                .map_err(|e| format!("Lỗi đọc phản hồi MCP HTTP: {e}"))?;
            let parsed: Value = serde_json::from_str(&text)
                .map_err(|_| "Phản hồi MCP HTTP không phải JSON hợp lệ.".to_owned())?;
            extract_jsonrpc_response(&parsed, id)?
                .ok_or_else(|| "Phản hồi JSON-RPC từ MCP HTTP không khớp request ID.".into())
        }
    }
}

fn extract_jsonrpc_response(parsed: &Value, expected_id: u64) -> Outcome<Option<Value>> {
    if let Some(arr) = parsed.as_array() {
        for item in arr {
            if let Some(res) = extract_jsonrpc_response(item, expected_id)? {
                return Ok(Some(res));
            }
        }
        return Ok(None);
    }
    let resp_id = parsed.get("id").and_then(|v| {
        v.as_u64()
            .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
    });
    if resp_id != Some(expected_id) {
        return Ok(None);
    }
    if let Some(err) = parsed.get("error") {
        let msg = err["message"]
            .as_str()
            .unwrap_or("MCP server trả về lỗi JSON-RPC.");
        return Err(format!("MCP lỗi: {msg}"));
    }
    Ok(Some(parsed.get("result").cloned().unwrap_or(Value::Null)))
}

fn parse_tools_list(result: &Value) -> Vec<McpTool> {
    let mut out = Vec::new();
    let Some(items) = result["tools"].as_array() else {
        return out;
    };
    for item in items {
        let Some(name) = item["name"].as_str().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let description = item["description"]
            .as_str()
            .unwrap_or("Công cụ từ MCP server")
            .trim()
            .chars()
            .take(600)
            .collect::<String>();
        let schema = item
            .get("inputSchema")
            .or_else(|| item.get("input_schema"))
            .map(normalize_input_schema)
            .unwrap_or_else(|| json!({"type": "object", "properties": {}}));
        out.push(McpTool {
            name: name.to_owned(),
            description,
            input_schema: schema,
        });
    }
    out
}

pub fn format_mcp_tool_result(raw: &Value) -> (Value, Option<(String, String)>) {
    let is_error = raw["isError"].as_bool().unwrap_or(false);
    let mut texts = Vec::new();
    let mut maybe_image: Option<(String, String)> = None;

    if let Some(contents) = raw["content"].as_array() {
        for part in contents {
            match part["type"].as_str().unwrap_or("") {
                "text" => {
                    if let Some(t) = part["text"].as_str() {
                        texts.push(t.to_owned());
                    }
                }
                "image" => {
                    if let (Some(data), Some(mime)) =
                        (part["data"].as_str(), part["mimeType"].as_str())
                    {
                        if maybe_image.is_none() && mime.starts_with("image/") {
                            maybe_image = Some((
                                "Ảnh từ MCP tool".into(),
                                format!("data:{mime};base64,{data}"),
                            ));
                        }
                        texts.push(format!("[Hình ảnh đính kèm: {mime}]"));
                    }
                }
                "resource" => {
                    if let Some(res) = part.get("resource") {
                        let uri = res["uri"].as_str().unwrap_or("");
                        if let Some(t) = res["text"].as_str() {
                            texts.push(format!("[Resource {uri}]\n{t}"));
                        } else {
                            texts.push(format!("[Resource {uri}]"));
                        }
                    }
                }
                _ => {
                    texts.push(part.to_string());
                }
            }
        }
    } else if let Some(structured) = raw.get("structuredContent") {
        texts.push(structured.to_string());
    } else {
        texts.push(raw.to_string());
    }

    let mut joined = texts.join("\n");
    let mut truncated = false;
    if joined.chars().count() > MAX_TOOL_OUTPUT_CHARS {
        joined = joined.chars().take(MAX_TOOL_OUTPUT_CHARS).collect();
        truncated = true;
    }

    if is_error {
        (
            json!({"error": joined, "is_mcp_error": true, "truncated": truncated}),
            maybe_image,
        )
    } else {
        (
            json!({"output": joined, "truncated": truncated}),
            maybe_image,
        )
    }
}

// ── McpManager (Stateful Pool + Config Store) ────────────────────────────────

#[derive(Default)]
pub struct McpManager {
    store_lock: Mutex<()>,
    stdio_pool: tokio::sync::Mutex<BTreeMap<String, Arc<tokio::sync::Mutex<StdioSession>>>>,
    http_pool: tokio::sync::Mutex<BTreeMap<String, Arc<tokio::sync::Mutex<HttpSession>>>>,
    cached_tools: Mutex<BTreeMap<String, Vec<McpTool>>>,
    last_errors: Mutex<BTreeMap<String, String>>,
    /// Maps OpenAI namespaced function name -> (server_id, original_tool_name)
    tool_lookup: Mutex<BTreeMap<String, (String, String)>>,
}

impl McpManager {
    pub fn load_store(&self, root: &Path) -> Outcome<McpStoreFile> {
        let _g = self.store_lock.lock().unwrap();
        Ok(read_json::<McpStoreFile>(&root.join("mcp.json"))?.unwrap_or(McpStoreFile {
            version: 1,
            servers: Vec::new(),
        }))
    }

    fn save_store(&self, root: &Path, store: &McpStoreFile) -> Outcome<()> {
        let _g = self.store_lock.lock().unwrap();
        write_json(&root.join("mcp.json"), store)
    }

    pub fn views(&self, root: &Path) -> Outcome<Vec<McpServerView>> {
        let store = self.load_store(root)?;
        let tools_map = self.cached_tools.lock().unwrap();
        let errs_map = self.last_errors.lock().unwrap();
        let mut list = Vec::with_capacity(store.servers.len());
        for s in store.servers {
            let cached = tools_map.get(&s.id);
            list.push(McpServerView {
                tool_count: cached.map(Vec::len),
                tools: cached
                    .map(|v| v.iter().map(|t| t.name.clone()).collect())
                    .unwrap_or_default(),
                last_error: errs_map.get(&s.id).cloned(),
                env_keys: s.encrypted_env.keys().cloned().collect(),
                header_keys: s.encrypted_headers.keys().cloned().collect(),
                id: s.id,
                name: s.name,
                transport: s.transport,
                command: s.command,
                args: s.args,
                cwd: s.cwd,
                url: s.url,
            });
        }
        Ok(list)
    }

    pub async fn upsert_server(
        &self,
        root: &Path,
        input: McpServerInput,
    ) -> Outcome<Vec<McpServerView>> {
        let name = input.name.trim();
        if name.is_empty() || name.chars().count() > 80 {
            return Err("Tên MCP server cần từ 1 đến 80 ký tự.".into());
        }
        let id = if input.id.trim().is_empty() {
            sanitize_id(name)
        } else {
            sanitize_id(&input.id)
        };
        if id.is_empty() {
            return Err("Mã định danh (ID) của MCP server không hợp lệ.".into());
        }
        let transport = input.transport.trim().to_ascii_lowercase();
        if !matches!(transport.as_str(), "stdio" | "http") {
            return Err("Loại kết nối MCP phải là 'stdio' hoặc 'http'.".into());
        }
        if transport == "stdio" && input.command.trim().is_empty() {
            return Err("Cần nhập lệnh thực thi (ví dụ: npx, uvx, node, python) cho MCP stdio.".into());
        }
        let clean_url = if transport == "http" {
            validate_mcp_url(&input.url)?.to_string()
        } else {
            String::new()
        };

        let mut store = self.load_store(root)?;
        let existing = store.servers.iter().find(|s| s.id == id).cloned();

        let mut encrypted_env = if input.keep_existing_secrets {
            existing
                .as_ref()
                .map(|e| e.encrypted_env.clone())
                .unwrap_or_default()
        } else {
            BTreeMap::new()
        };
        for (k, v) in encrypt_map(&input.env)? {
            encrypted_env.insert(k, v);
        }

        let mut encrypted_headers = if input.keep_existing_secrets {
            existing
                .as_ref()
                .map(|e| e.encrypted_headers.clone())
                .unwrap_or_default()
        } else {
            BTreeMap::new()
        };
        for (k, v) in encrypt_map(&input.headers)? {
            encrypted_headers.insert(k, v);
        }

        let entry = McpServerEntry {
            id: id.clone(),
            name: name.to_owned(),
            transport,
            command: input.command.trim().to_owned(),
            args: input
                .args
                .into_iter()
                .map(|a| a.trim().to_owned())
                .filter(|a| !a.is_empty())
                .collect(),
            cwd: input.cwd.trim().to_owned(),
            url: clean_url,
            encrypted_env,
            encrypted_headers,
        };

        if let Some(slot) = store.servers.iter_mut().find(|s| s.id == id) {
            *slot = entry;
        } else {
            if store.servers.len() >= 32 {
                return Err("Đã đạt giới hạn 32 MCP server.".into());
            }
            store.servers.push(entry);
        }
        store.version = 1;
        self.save_store(root, &store)?;
        self.disconnect(&id).await;
        self.cached_tools.lock().unwrap().remove(&id);
        self.last_errors.lock().unwrap().remove(&id);
        self.views(root)
    }

    pub async fn remove_server(&self, root: &Path, id: &str) -> Outcome<Vec<McpServerView>> {
        let mut store = self.load_store(root)?;
        store.servers.retain(|s| s.id != id);
        self.save_store(root, &store)?;
        self.disconnect(id).await;
        self.cached_tools.lock().unwrap().remove(id);
        self.last_errors.lock().unwrap().remove(id);
        self.tool_lookup
            .lock()
            .unwrap()
            .retain(|_, (sid, _)| sid != id);
        self.views(root)
    }

    pub async fn import_json(
        &self,
        root: &Path,
        raw_json: &str,
    ) -> Outcome<(usize, Vec<McpServerView>)> {
        let parsed = parse_mcp_servers_json(raw_json)?;
        if parsed.is_empty() {
            return Err("Không tìm thấy mục MCP server nào trong JSON đã dán.".into());
        }
        let count = parsed.len();
        for item in parsed {
            self.upsert_server(root, item).await?;
        }
        Ok((count, self.views(root)?))
    }

    pub async fn disconnect(&self, id: &str) {
        self.stdio_pool.lock().await.remove(id);
        self.http_pool.lock().await.remove(id);
    }

    pub fn stop_all(&self) {
        if let Ok(mut pool) = self.stdio_pool.try_lock() {
            pool.clear();
        }
        if let Ok(mut pool) = self.http_pool.try_lock() {
            pool.clear();
        }
    }

    fn find_entry(&self, root: &Path, id: &str) -> Outcome<McpServerEntry> {
        let store = self.load_store(root)?;
        store
            .servers
            .into_iter()
            .find(|s| s.id == id)
            .ok_or_else(|| format!("Không tìm thấy cấu hình MCP server '{id}'."))
    }

    pub async fn refresh_server_tools(
        &self,
        root: &Path,
        client: &Client,
        id: &str,
    ) -> Outcome<Vec<McpTool>> {
        let entry = self.find_entry(root, id)?;
        self.disconnect(id).await;
        let res = if entry.transport == "http" {
            self.fetch_http_tools(client, &entry).await
        } else {
            self.fetch_stdio_tools(&entry).await
        };
        match res {
            Ok(tools) => {
                self.register_tools_cache(id, &tools);
                self.last_errors.lock().unwrap().remove(id);
                Ok(tools)
            }
            Err(err) => {
                self.last_errors
                    .lock()
                    .unwrap()
                    .insert(id.to_owned(), err.clone());
                Err(err)
            }
        }
    }

    fn register_tools_cache(&self, server_id: &str, tools: &[McpTool]) {
        self.cached_tools
            .lock()
            .unwrap()
            .insert(server_id.to_owned(), tools.to_vec());
        let mut lookup = self.tool_lookup.lock().unwrap();
        lookup.retain(|_, (sid, _)| sid != server_id);
        for t in tools {
            let ns = build_namespaced_tool_name(server_id, &t.name);
            lookup.insert(ns, (server_id.to_owned(), t.name.clone()));
        }
    }

    async fn get_or_connect_stdio(
        &self,
        entry: &McpServerEntry,
    ) -> Outcome<Arc<tokio::sync::Mutex<StdioSession>>> {
        {
            let pool = self.stdio_pool.lock().await;
            if let Some(existing) = pool.get(&entry.id) {
                let alive = existing.lock().await.is_alive();
                if alive {
                    return Ok(existing.clone());
                }
            }
        }
        let session = Arc::new(tokio::sync::Mutex::new(StdioSession::connect(entry).await?));
        self.stdio_pool
            .lock()
            .await
            .insert(entry.id.clone(), session.clone());
        Ok(session)
    }

    async fn get_or_connect_http(
        &self,
        client: &Client,
        entry: &McpServerEntry,
    ) -> Outcome<Arc<tokio::sync::Mutex<HttpSession>>> {
        {
            let pool = self.http_pool.lock().await;
            if let Some(existing) = pool.get(&entry.id) {
                return Ok(existing.clone());
            }
        }
        let session = Arc::new(tokio::sync::Mutex::new(
            HttpSession::connect(client, entry).await?,
        ));
        self.http_pool
            .lock()
            .await
            .insert(entry.id.clone(), session.clone());
        Ok(session)
    }

    async fn fetch_stdio_tools(&self, entry: &McpServerEntry) -> Outcome<Vec<McpTool>> {
        let session = self.get_or_connect_stdio(entry).await?;
        let mut guard = session.lock().await;
        let mut all = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..10 {
            let params = cursor.as_ref().map(|c| json!({"cursor": c}));
            let res = tokio::time::timeout(
                Duration::from_secs(20),
                guard.request("tools/list", params),
            )
            .await
            .map_err(|_| format!("MCP server '{}' quá thời gian chờ khi lấy danh sách tool.", entry.name))??;
            all.extend(parse_tools_list(&res));
            cursor = res["nextCursor"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            if cursor.is_none() {
                break;
            }
        }
        Ok(all)
    }

    async fn fetch_http_tools(
        &self,
        client: &Client,
        entry: &McpServerEntry,
    ) -> Outcome<Vec<McpTool>> {
        let session = self.get_or_connect_http(client, entry).await?;
        let mut guard = session.lock().await;
        let mut all = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..10 {
            let params = cursor.as_ref().map(|c| json!({"cursor": c}));
            let res = guard
                .request(client, "tools/list", params, Duration::from_secs(20))
                .await?;
            all.extend(parse_tools_list(&res));
            cursor = res["nextCursor"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            if cursor.is_none() {
                break;
            }
        }
        Ok(all)
    }

    /// Ensures enabled MCP servers for the workspace have discovered their tool schemas.
    pub async fn ensure_workspace_tools(
        &self,
        root: &Path,
        client: &Client,
        enabled_ids: &[String],
    ) {
        if enabled_ids.is_empty() {
            return;
        }
        let store = match self.load_store(root) {
            Ok(s) => s,
            Err(_) => return,
        };
        for id in enabled_ids {
            let already_cached = self.cached_tools.lock().unwrap().contains_key(id);
            if already_cached {
                continue;
            }
            let Some(entry) = store.servers.iter().find(|s| &s.id == id) else {
                continue;
            };
            let fetched = if entry.transport == "http" {
                self.fetch_http_tools(client, entry).await
            } else {
                self.fetch_stdio_tools(entry).await
            };
            match fetched {
                Ok(tools) => {
                    self.register_tools_cache(id, &tools);
                    self.last_errors.lock().unwrap().remove(id);
                }
                Err(err) => {
                    self.last_errors.lock().unwrap().insert(id.clone(), err);
                }
            }
        }
    }

    pub fn workspace_tool_schemas(&self, enabled_ids: &[String]) -> Vec<Value> {
        if enabled_ids.is_empty() {
            return Vec::new();
        }
        let cached = self.cached_tools.lock().unwrap();
        let mut schemas = Vec::new();
        for server_id in enabled_ids {
            let Some(tools) = cached.get(server_id) else {
                continue;
            };
            for tool in tools {
                let fn_name = build_namespaced_tool_name(server_id, &tool.name);
                schemas.push(json!({
                    "type": "function",
                    "function": {
                        "name": fn_name,
                        "description": format!("[MCP: {server_id}] {}", tool.description),
                        "parameters": tool.input_schema,
                    }
                }));
            }
        }
        schemas
    }

    pub fn resolve_namespaced_tool(&self, fn_name: &str) -> Option<(String, String)> {
        if !fn_name.starts_with("mcp__") {
            return None;
        }
        if let Some(found) = self.tool_lookup.lock().unwrap().get(fn_name).cloned() {
            return Some(found);
        }
        let rest = fn_name.strip_prefix("mcp__")?;
        let (server_id, tool_name) = rest.split_once("__")?;
        if server_id.is_empty() || tool_name.is_empty() {
            return None;
        }
        Some((server_id.to_owned(), tool_name.to_owned()))
    }

    pub async fn call_tool(
        &self,
        root: &Path,
        client: &Client,
        enabled_ids: &[String],
        fn_name: &str,
        arguments_json: &str,
    ) -> Outcome<(Value, Option<(String, String)>)> {
        let (server_id, tool_name) = self
            .resolve_namespaced_tool(fn_name)
            .ok_or_else(|| "Tên công cụ MCP không hợp lệ.".to_owned())?;
        if !enabled_ids.iter().any(|id| id == &server_id) {
            return Err(format!(
                "MCP server '{server_id}' đang tắt trong Workspace hiện tại."
            ));
        }
        let args_val: Value = if arguments_json.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(arguments_json)
                .map_err(|_| "Tham số truyền cho MCP tool không phải JSON hợp lệ.".to_owned())?
        };
        let entry = self.find_entry(root, &server_id)?;
        let params = json!({
            "name": tool_name,
            "arguments": args_val,
        });

        let raw_result = if entry.transport == "http" {
            let session = self.get_or_connect_http(client, &entry).await?;
            let first = {
                let mut guard = session.lock().await;
                guard
                    .request(client, "tools/call", Some(params.clone()), Duration::from_secs(60))
                    .await
            };
            match first {
                Ok(v) => v,
                Err(_) => {
                    self.disconnect(&server_id).await;
                    let reconnected = self.get_or_connect_http(client, &entry).await?;
                    let mut guard = reconnected.lock().await;
                    guard
                        .request(client, "tools/call", Some(params), Duration::from_secs(60))
                        .await?
                }
            }
        } else {
            let session = self.get_or_connect_stdio(&entry).await?;
            let first = {
                let mut guard = session.lock().await;
                tokio::time::timeout(
                    Duration::from_secs(60),
                    guard.request("tools/call", Some(params.clone())),
                )
                .await
                .map_err(|_| format!("MCP tool '{tool_name}' vượt quá thời gian chờ 60s."))
                .and_then(|r| r)
            };
            match first {
                Ok(v) => v,
                Err(_) if !session.lock().await.is_alive() => {
                    self.disconnect(&server_id).await;
                    let reconnected = self.get_or_connect_stdio(&entry).await?;
                    let mut guard = reconnected.lock().await;
                    tokio::time::timeout(
                        Duration::from_secs(60),
                        guard.request("tools/call", Some(params)),
                    )
                    .await
                    .map_err(|_| format!("MCP tool '{tool_name}' vượt quá thời gian chờ 60s."))??
                }
                Err(e) => return Err(e),
            }
        };

        Ok(format_mcp_tool_result(&raw_result))
    }
}

/// Parses Claude Desktop / Cursor / Antigravity `mcpServers` JSON configurations.
pub fn parse_mcp_servers_json(raw: &str) -> Outcome<Vec<McpServerInput>> {
    let val: Value =
        serde_json::from_str(raw.trim()).map_err(|e| format!("JSON không hợp lệ: {e}"))?;
    let root_obj = val
        .as_object()
        .ok_or("Nội dung dán cần là một JSON object.")?;

    let servers_obj = root_obj
        .get("mcpServers")
        .and_then(Value::as_object)
        .or_else(|| root_obj.get("servers").and_then(Value::as_object))
        .unwrap_or(root_obj);

    let mut out = Vec::new();
    for (key, spec) in servers_obj {
        let Some(spec_obj) = spec.as_object() else {
            continue;
        };
        let url = spec_obj
            .get("url")
            .or_else(|| spec_obj.get("serverUrl"))
            .or_else(|| spec_obj.get("httpUrl"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_owned();
        let command = spec_obj
            .get("command")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_owned();

        if url.is_empty() && command.is_empty() {
            continue;
        }
        let transport = if !url.is_empty() { "http" } else { "stdio" };
        let args = spec_obj
            .get("args")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let cwd = spec_obj
            .get("cwd")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_owned();

        let mut env = BTreeMap::new();
        if let Some(env_obj) = spec_obj.get("env").and_then(Value::as_object) {
            for (ek, ev) in env_obj {
                if let Some(s) = ev.as_str() {
                    env.insert(ek.clone(), s.to_owned());
                } else if !ev.is_null() {
                    env.insert(ek.clone(), ev.to_string());
                }
            }
        }

        let mut headers = BTreeMap::new();
        if let Some(hdr_obj) = spec_obj.get("headers").and_then(Value::as_object) {
            for (hk, hv) in hdr_obj {
                if let Some(s) = hv.as_str() {
                    headers.insert(hk.clone(), s.to_owned());
                }
            }
        }

        let id = sanitize_id(key);
        if id.is_empty() {
            continue;
        }
        out.push(McpServerInput {
            id,
            name: key.trim().chars().take(80).collect(),
            transport: transport.into(),
            command,
            args,
            cwd,
            url,
            env,
            headers,
            keep_existing_secrets: false,
        });
    }
    Ok(out)
}

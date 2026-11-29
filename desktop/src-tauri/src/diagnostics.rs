use crate::{assistant, chat::Outcome, local, mcp, updater, voice};
use regex::Regex;
use serde_json::Value;
use std::{
    fs,
    io::Write,
    os::windows::process::CommandExt,
    path::Path,
    process::Command,
    sync::{Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};
use sysinfo::System;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const MAX_LOG_BYTES: u64 = 512 * 1024; // 512 KB cap
const KEEP_LOG_BYTES: usize = 340 * 1024;

static LOG_WRITE_LOCK: Mutex<()> = Mutex::new(());

struct RedactPatterns {
    bearer: Regex,
    prefixed_tokens: Regex,
    kv_secrets: Regex,
    url_userinfo: Regex,
}

fn patterns() -> &'static RedactPatterns {
    static PATTERNS: OnceLock<RedactPatterns> = OnceLock::new();
    PATTERNS.get_or_init(|| RedactPatterns {
        bearer: Regex::new(r"(?i)\b(Bearer)\s+[A-Za-z0-9._~+/=-]{6,}").unwrap(),
        prefixed_tokens: Regex::new(
            r"\b(?:sk-[A-Za-z0-9_-]{8,}|ghp_[A-Za-z0-9]{10,}|gho_[A-Za-z0-9]{10,}|ghu_[A-Za-z0-9]{10,}|ghs_[A-Za-z0-9]{10,}|github_pat_[A-Za-z0-9_]{12,}|hf_[A-Za-z0-9]{10,}|xox[baprs]-[A-Za-z0-9-]{10,}|AIza[0-9A-Za-z_-]{16,})\b",
        )
        .unwrap(),
        kv_secrets: Regex::new(
            r#"(?i)(["']?(?:api[-_]?key|access[-_]?token|refresh[-_]?token|auth[-_]?token|secret|password|authorization|x-api-key)["']?\s*[:=]\s*["']?)([^\s"',;}\]]{4,})"#,
        )
        .unwrap(),
        url_userinfo: Regex::new(r"(https?://)([^/\s:@]+:[^/\s@]+)@").unwrap(),
    })
}

pub fn redact_secrets(raw: &str) -> String {
    let p = patterns();
    let step1 = p.bearer.replace_all(raw, "$1 [REDACTED]");
    let step2 = p.prefixed_tokens.replace_all(&step1, "[REDACTED_KEY]");
    let step3 = p.kv_secrets.replace_all(&step2, "${1}[REDACTED]");
    p.url_userinfo
        .replace_all(&step3, "${1}[REDACTED]@")
        .into_owned()
}

pub fn log_event(root: &Path, level: &str, subsystem: &str, message: &str) {
    let cleaned = redact_secrets(message.trim());
    if cleaned.is_empty() {
        return;
    }
    let _guard = match LOG_WRITE_LOCK.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    let _ = fs::create_dir_all(root);
    let path = root.join("diagnostics.log");
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let single_line = cleaned.replace(['\r', '\n'], " ");
    let entry = format!("[{ts}] [{level}] [{subsystem}] {single_line}\n");

    if let Ok(meta) = fs::metadata(&path) {
        if meta.len().saturating_add(entry.len() as u64) > MAX_LOG_BYTES {
            if let Ok(existing) = fs::read(&path) {
                let keep_from = existing.len().saturating_sub(KEEP_LOG_BYTES);
                let aligned = existing[keep_from..]
                    .iter()
                    .position(|&b| b == b'\n')
                    .map(|idx| keep_from + idx + 1)
                    .unwrap_or(keep_from);
                let mut rotated = Vec::with_capacity(existing.len() - aligned + entry.len());
                rotated.extend_from_slice(&existing[aligned..]);
                rotated.extend_from_slice(entry.as_bytes());
                let _ = fs::write(&path, rotated);
                return;
            }
        }
    }

    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = file.write_all(entry.as_bytes());
    }
}

pub fn read_tail_lines(path: &Path, max_lines: usize) -> Vec<String> {
    let Ok(bytes) = fs::read(path) else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..]
        .iter()
        .map(|l| redact_secrets(l))
        .collect()
}

fn query_windows_version_string() -> String {
    let name = System::long_os_version().unwrap_or_else(|| "Windows".into());
    let kernel = System::kernel_version().unwrap_or_default();
    let arch = std::env::consts::ARCH;
    if !kernel.is_empty() {
        return format!("{name} (Build {kernel}, {arch})");
    }
    if let Ok(out) = Command::new("cmd.exe")
        .args(["/C", "ver"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        let ver = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if !ver.is_empty() {
            return format!("{ver} ({arch})");
        }
    }
    format!("{name} ({arch})")
}

fn sanitize_endpoint_host(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "(trống)".into();
    }
    match reqwest::Url::parse(trimmed) {
        Ok(url) => {
            let scheme = url.scheme();
            let host = url.host_str().unwrap_or("unknown");
            match url.port() {
                Some(port) => format!("{scheme}://{host}:{port}{}", url.path()),
                None => format!("{scheme}://{host}{}", url.path()),
            }
        }
        Err(_) => redact_secrets(trimmed),
    }
}

pub struct DiagnosticContext<'a> {
    pub root: &'a Path,
    pub base_url: &'a str,
    pub active_cloud_model: &'a str,
    pub has_cloud_key: bool,
    pub has_stt_key: bool,
    pub has_tts_key: bool,
    pub local_only: bool,
    pub fallback: bool,
    pub llm_backend: &'a str,
    pub local_model_id: &'a str,
    pub voice_settings: &'a voice::VoiceSettings,
    pub workspace_count: usize,
    pub active_workspace_name: &'a str,
    pub active_workspace_tools: usize,
    pub mcp_servers: &'a [mcp::McpServerView],
    pub hotkey_warning: Option<&'a str>,
}

pub fn build_diagnostic_report(ctx: &DiagnosticContext<'_>) -> Outcome<String> {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut sys = System::new();
    sys.refresh_memory();
    sys.refresh_cpu_usage();
    let cpu_brand = sys
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown CPU".into());
    let cpu_cores = sys.cpus().len();
    let total_ram_mb = sys.total_memory() / (1024 * 1024);
    let avail_ram_mb = sys.available_memory() / (1024 * 1024);
    let gpus = assistant::query_gpus();
    let win_ver = query_windows_version_string();

    let local_folder = ctx.root.join("qwen");
    let local_views = local::views(&local_folder, ctx.local_model_id);
    let llama_runtime_ok = local_folder.join("runtime/llama-server.exe").is_file();

    let voice_pack = voice::load_pack(ctx.root);
    let voice_summary = voice::voice_pack_summary(ctx.root, ctx.voice_settings);
    let piper_status = voice::piper_standalone_status(ctx.root);
    let whisper_vulkan = voice::is_whisper_vulkan_ready(ctx.root);
    let oww_files = voice::resolve_oww_dir(ctx.root).is_some();
    let oww_runnable = voice::is_oww_runnable(ctx.root);
    let stt_models = voice::list_local_stt_models(ctx.root);
    let devices = voice::list_devices();
    let mcp_runtimes = mcp::detect_runtimes();

    let mut out = String::with_capacity(8192);
    out.push_str("============================================================\n");
    out.push_str("        JARVIS DESKTOP — BÁO CÁO CHẨN ĐOÁN HỆ THỐNG         \n");
    out.push_str("============================================================\n");
    out.push_str(&format!("Phiên bản Jarvis : v{}\n", updater::CURRENT_VERSION));
    out.push_str(&format!("Thời điểm xuất   : epoch {ts}\n"));
    out.push_str(&format!("Hệ điều hành     : {win_ver}\n"));
    out.push_str(&format!("CPU              : {cpu_brand} ({cpu_cores} luồng)\n"));
    out.push_str(&format!(
        "RAM hệ thống     : trống {avail_ram_mb} MB / tổng {total_ram_mb} MB\n"
    ));

    out.push_str("\n--- GPU & VRAM (DXGI) ---\n");
    if gpus.is_empty() {
        out.push_str("Không phát hiện adapter DXGI rời/tích hợp.\n");
    } else {
        for (i, g) in gpus.iter().enumerate() {
            let name = g["name"].as_str().unwrap_or("GPU");
            let total = g["vram_total_mb"].as_u64().unwrap_or(0);
            let used = g["vram_used_mb"]
                .as_u64()
                .map(|u| format!("{u} MB"))
                .unwrap_or_else(|| "N/A".into());
            out.push_str(&format!("GPU #{}: {name} · VRAM đang dùng {used} / {total} MB\n", i + 1));
        }
    }

    out.push_str("\n--- CẤU HÌNH AI & RUNTIME CỤC BỘ ---\n");
    out.push_str(&format!(
        "Chế độ hoạt động : {}\n",
        if ctx.local_only {
            "Chỉ Offline (local_only)"
        } else {
            "Cloud chính + dự phòng cục bộ"
        }
    ));
    out.push_str(&format!(
        "Cloud Endpoint   : {} (đã lưu khóa API: {})\n",
        sanitize_endpoint_host(ctx.base_url),
        if ctx.has_cloud_key { "Có" } else { "Không" }
    ));
    out.push_str(&format!(
        "Model Workspace  : {}\n",
        if ctx.active_cloud_model.is_empty() {
            "(chưa chọn)"
        } else {
            ctx.active_cloud_model
        }
    ));
    out.push_str(&format!(
        "Fallback cục bộ  : {} · Backend LLM: {}\n",
        ctx.fallback, ctx.llm_backend
    ));
    out.push_str(&format!(
        "llama-server.exe : {}\n",
        if llama_runtime_ok { "Đã cài" } else { "Chưa cài" }
    ));
    let installed_llms: Vec<String> = local_views
        .iter()
        .filter(|m| m.installed)
        .map(|m| {
            if m.active {
                format!("{} [Đang chọn]", m.id)
            } else {
                m.id.clone()
            }
        })
        .collect();
    out.push_str(&format!(
        "Model GGUF đã cài: {}\n",
        if installed_llms.is_empty() {
            "(chưa có)".into()
        } else {
            installed_llms.join(", ")
        }
    ));

    out.push_str("\n--- GIỌNG NÓI (STT / TTS / AUDIO) ---\n");
    out.push_str(&format!(
        "STT Provider     : {} · Backend STT: {} · Whisper Vulkan DLL: {}\n",
        ctx.voice_settings.stt_provider,
        ctx.voice_settings.stt_backend,
        if whisper_vulkan { "Có (GPU)" } else { "Không (CPU)" }
    ));
    out.push_str(&format!(
        "Whisper Pack     : {} · Models (.bin): {}\n",
        if voice_pack.is_some() { "Sẵn sàng" } else { "Chưa cài" },
        if stt_models.is_empty() {
            "(trống)".into()
        } else {
            stt_models.join(", ")
        }
    ));
    out.push_str(&format!(
        "Cloud STT        : URL={} · Khóa riêng={}\n",
        sanitize_endpoint_host(&ctx.voice_settings.stt_cloud_url),
        if ctx.has_stt_key { "Có" } else { "Dùng khóa chính/Không" }
    ));
    out.push_str(&format!(
        "TTS Provider     : {} · Giọng Việt: {} · Giọng Anh: {}\n",
        ctx.voice_settings.tts_provider,
        ctx.voice_settings.voice_vi,
        ctx.voice_settings.voice_en
    ));
    out.push_str(&format!(
        "Piper Standalone : exe={} · Tiếng Việt={} · Tiếng Anh={}\n",
        piper_status.has_exe, piper_status.has_vi, piper_status.has_en
    ));
    out.push_str(&format!(
        "Python TTS Pack  : python={} · VieNeu={}\n",
        voice_summary.python_tts_ready,
        voice_summary.vieneu_ready
    ));
    out.push_str(&format!(
        "Cloud TTS        : URL={} · Model={} · Voice={} · Khóa riêng={}\n",
        sanitize_endpoint_host(&ctx.voice_settings.tts_cloud_url),
        ctx.voice_settings.tts_cloud_model,
        ctx.voice_settings.tts_cloud_voice,
        if ctx.has_tts_key { "Có" } else { "Dùng khóa chính/Không" }
    ));
    out.push_str(&format!(
        "Wake Word        : bật={} · engine={} · openWakeWord ONNX (files={}, runnable={})\n",
        ctx.voice_settings.wake_word, ctx.voice_settings.wake_engine, oww_files, oww_runnable
    ));
    out.push_str(&format!(
        "Thiết bị âm thanh: {} mic, {} loa · Cảnh báo phím tắt: {}\n",
        devices.mics.len(),
        devices.speakers.len(),
        ctx.hotkey_warning.unwrap_or("Không")
    ));

    out.push_str("\n--- WORKSPACE & MCP SERVERS ---\n");
    out.push_str(&format!(
        "Workspaces       : {} (Đang mở: '{}' · {} công cụ native bật)\n",
        ctx.workspace_count, ctx.active_workspace_name, ctx.active_workspace_tools
    ));
    out.push_str(&format!(
        "MCP Runtimes     : npx={} · uvx={} · node={} · python={} · docker={} · winget={}\n",
        mcp_runtimes.npx,
        mcp_runtimes.uvx,
        mcp_runtimes.node,
        mcp_runtimes.python,
        mcp_runtimes.docker,
        mcp_runtimes.winget
    ));
    if ctx.mcp_servers.is_empty() {
        out.push_str("MCP đã cài       : (chưa khai báo)\n");
    } else {
        for srv in ctx.mcp_servers {
            let tools_info = srv
                .tool_count
                .map(|n| format!("{n} tools"))
                .unwrap_or_else(|| "chưa kiểm tra".into());
            let err_info = srv
                .last_error
                .as_deref()
                .map(|e| format!(" · lỗi: {}", redact_secrets(e)))
                .unwrap_or_default();
            out.push_str(&format!(
                "  - {} ({}, {}) · {}{}\n",
                srv.name, srv.id, srv.transport, tools_info, err_info
            ));
        }
    }

    out.push_str("\n--- 200 DÒNG LOG VẬN HÀNH GẦN NHẤT (diagnostics.log) ---\n");
    let diag_lines = read_tail_lines(&ctx.root.join("diagnostics.log"), 200);
    if diag_lines.is_empty() {
        out.push_str("(Chưa ghi nhận lỗi vận hành nào trong diagnostics.log)\n");
    } else {
        for line in diag_lines {
            out.push_str(&line);
            out.push('\n');
        }
    }

    let wake_lines = read_tail_lines(&ctx.root.join("voice/wake.log"), 40);
    if !wake_lines.is_empty() {
        out.push_str("\n--- 40 DÒNG WAKE/STT LOG GẦN NHẤT (voice/wake.log) ---\n");
        for line in wake_lines {
            out.push_str(&line);
            out.push('\n');
        }
    }

    let audit_lines = read_tail_lines(&ctx.root.join("audit.jsonl"), 30);
    if !audit_lines.is_empty() {
        out.push_str("\n--- 30 MỤC KIỂM TOÁN CÔNG CỤ GẦN NHẤT (audit.jsonl) ---\n");
        for raw_line in audit_lines {
            if let Ok(val) = serde_json::from_str::<Value>(&raw_line) {
                let t = val["time"].as_u64().unwrap_or(0);
                let tool = val["tool"].as_str().unwrap_or("?");
                let res = val["result"].as_str().unwrap_or("?");
                out.push_str(&format!("[{t}] tool={tool} result={res}\n"));
            }
        }
    }

    Ok(redact_secrets(&out))
}

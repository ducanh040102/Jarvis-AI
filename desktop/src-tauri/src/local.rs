use crate::chat::{Outcome, Provider};
use futures_util::StreamExt;
use reqwest::{Client, Url};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Seek, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Mutex,
    time::Duration,
};
use tauri::ipc::Channel;

pub const MODEL: &str = "qwen3.5-4b";
const QWEN_4B_SHA: &str = "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4";
const RUNTIME_URL: &str =
    "https://github.com/ggml-org/llama.cpp/releases/download/b12651/llama-b12651-bin-win-vulkan-x64.zip";
const RUNTIME_SHA: &str = "e58fa9a137d8046c69334005ad6fb3e904ddc7e56f2a61ad1b844335826ef3f4";

#[derive(Clone, Debug)]
pub struct LocalModelSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub family: &'static str,
    pub gguf: &'static str,
    pub url: &'static str,
    pub sha256: Option<&'static str>,
    pub size_label: &'static str,
    pub vram_hint: &'static str,
    pub quality_score: f32,
    pub speed_score: f32,
    pub description: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub struct LocalModelView {
    pub id: String,
    pub name: String,
    pub family: String,
    pub size_label: String,
    pub vram_hint: String,
    pub quality_score: f32,
    pub speed_score: f32,
    pub description: String,
    pub installed: bool,
    pub active: bool,
    pub path: Option<String>,
    pub disk_bytes: Option<u64>,
}

pub fn catalog() -> Vec<LocalModelSpec> {
    vec![
        LocalModelSpec {
            id: "llama-3.2-3b",
            name: "Llama 3.2 3B Instruct",
            family: "Meta",
            gguf: "Llama-3.2-3B-Instruct-Q4_K_M.gguf",
            url: "https://huggingface.co/unsloth/Llama-3.2-3B-Instruct-GGUF/resolve/main/Llama-3.2-3B-Instruct-Q4_K_M.gguf",
            sha256: None,
            size_label: "~2,0 GB",
            vram_hint: "RAM/VRAM ≥ 4 GB",
            quality_score: 3.5,
            speed_score: 5.0,
            description: "Siêu nhẹ, phản hồi cực nhanh trên laptop văn phòng hoặc khi chỉ chạy bằng CPU.",
        },
        LocalModelSpec {
            id: "phi-4-mini",
            name: "Phi-4 Mini Instruct (3.8B)",
            family: "Microsoft",
            gguf: "Phi-4-mini-instruct-Q4_K_M.gguf",
            url: "https://huggingface.co/unsloth/Phi-4-mini-instruct-GGUF/resolve/main/Phi-4-mini-instruct-Q4_K_M.gguf",
            sha256: None,
            size_label: "~2,5 GB",
            vram_hint: "RAM/VRAM ≥ 4 GB",
            quality_score: 4.0,
            speed_score: 4.5,
            description: "Mạnh về tư duy logic, toán học, lập trình cơ bản và gọi công cụ (function calling).",
        },
        LocalModelSpec {
            id: "gemma-3-4b",
            name: "Gemma 3 4B Instruct",
            family: "Google",
            gguf: "gemma-3-4b-it-Q4_K_M.gguf",
            url: "https://huggingface.co/unsloth/gemma-3-4b-it-GGUF/resolve/main/gemma-3-4b-it-Q4_K_M.gguf",
            sha256: None,
            size_label: "~2,5 GB",
            vram_hint: "RAM/VRAM ≥ 6 GB",
            quality_score: 4.2,
            speed_score: 4.3,
            description: "Diễn đạt tiếng Việt tự nhiên, cân bằng tốt giữa chất lượng hội thoại và tốc độ.",
        },
        LocalModelSpec {
            id: "qwen3.5-4b",
            name: "Qwen 3.5 4B (Mặc định)",
            family: "Alibaba",
            gguf: "Qwen3.5-4B-Q4_K_M.gguf",
            url: "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/main/Qwen3.5-4B-Q4_K_M.gguf",
            sha256: Some(QWEN_4B_SHA),
            size_label: "~2,8 GB",
            vram_hint: "RAM/VRAM ≥ 6 GB",
            quality_score: 4.3,
            speed_score: 4.2,
            description: "Tiếng Việt rất tốt, gọi công cụ ổn định — lựa chọn mặc định cân bằng cho đa số máy.",
        },
        LocalModelSpec {
            id: "deepseek-r1-qwen-7b",
            name: "DeepSeek R1 Distill Qwen 7B",
            family: "DeepSeek",
            gguf: "DeepSeek-R1-Distill-Qwen-7B-Q4_K_M.gguf",
            url: "https://huggingface.co/unsloth/DeepSeek-R1-Distill-Qwen-7B-GGUF/resolve/main/DeepSeek-R1-Distill-Qwen-7B-Q4_K_M.gguf",
            sha256: None,
            size_label: "~4,7 GB",
            vram_hint: "RAM/VRAM ≥ 8 GB",
            quality_score: 4.5,
            speed_score: 3.4,
            description: "Chuyên suy luận sâu, phân tích bài toán phức tạp và gỡ lỗi code tốt hơn nhóm 3B–4B.",
        },
        LocalModelSpec {
            id: "qwen3.5-9b",
            name: "Qwen 3.5 9B",
            family: "Alibaba",
            gguf: "Qwen3.5-9B-Q4_K_M.gguf",
            url: "https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/resolve/main/Qwen3.5-9B-Q4_K_M.gguf",
            sha256: None,
            size_label: "~5,7 GB",
            vram_hint: "RAM/VRAM ≥ 10 GB",
            quality_score: 4.9,
            speed_score: 2.8,
            description: "Chất lượng cao nhất trong nhóm cục bộ, tiếng Việt & lập trình xuất sắc (khuyên dùng GPU 8GB+).",
        },
    ]
}

pub fn find_spec(model_id: &str) -> Option<LocalModelSpec> {
    let target = model_id.trim();
    catalog().into_iter().find(|m| m.id == target)
}

pub fn resolve_model_id(model_id: &str) -> &'static str {
    find_spec(model_id).map(|m| m.id).unwrap_or(MODEL)
}

pub fn views(folder: &Path, active_id: &str) -> Vec<LocalModelView> {
    let resolved = resolve_model_id(active_id);
    let has_runtime = folder.join("runtime/llama-server.exe").is_file();
    catalog()
        .into_iter()
        .map(|spec| {
            let model_file = folder.join(spec.gguf);
            let file_exists = model_file.is_file();
            LocalModelView {
                installed: has_runtime && file_exists,
                active: spec.id == resolved,
                id: spec.id.to_owned(),
                name: spec.name.to_owned(),
                family: spec.family.to_owned(),
                size_label: spec.size_label.to_owned(),
                vram_hint: spec.vram_hint.to_owned(),
                quality_score: spec.quality_score,
                speed_score: spec.speed_score,
                description: spec.description.to_owned(),
                path: file_exists.then(|| crate::resources::clean_display_path(&model_file)),
                disk_bytes: file_exists
                    .then(|| fs::metadata(&model_file).ok().map(|m| m.len()))
                    .flatten(),
            }
        })
        .collect()
}

struct Worker {
    child: Child,
    url: Url,
    key: String,
    model_id: String,
    backend: String,
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Default)]
pub struct Local {
    worker: Mutex<Option<Worker>>,
    pub gate: tokio::sync::Mutex<()>,
}

pub fn ready_for(path: &Path, model_id: &str) -> bool {
    let spec = find_spec(model_id).unwrap_or_else(|| find_spec(MODEL).unwrap());
    path.join(spec.gguf).is_file() && path.join("runtime/llama-server.exe").is_file()
}

pub fn ready(path: &Path) -> bool {
    ready_for(path, MODEL)
}

impl Local {
    pub fn stop(&self) {
        let _ = self.worker.lock().expect("local worker").take();
    }

    pub async fn provider(
        &self,
        _client: &Client,
        folder: &Path,
        model_id: &str,
        backend: &str,
    ) -> Outcome<Provider> {
        let spec = find_spec(model_id).unwrap_or_else(|| find_spec(MODEL).unwrap());
        if !ready_for(folder, spec.id) {
            return Err(format!(
                "Chưa cài model cục bộ {} trong Cài đặt.",
                spec.name
            ));
        }
        let (url, key) = {
            let mut guard = self.worker.lock().expect("local worker");
            if guard.as_mut().is_some_and(|w| {
                !matches!(w.child.try_wait(), Ok(None))
                    || w.model_id != spec.id
                    || w.backend != backend
            }) {
                let _ = guard.take();
            }
            if guard.is_none() {
                let listener =
                    std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
                let port = listener
                    .local_addr()
                    .map_err(|e| e.to_string())?
                    .port()
                    .to_string();
                let url = Url::parse(&format!("http://127.0.0.1:{port}/v1")).unwrap();
                let mut secret = [0; 32];
                getrandom::fill(&mut secret).map_err(|e| e.to_string())?;
                let key: String = secret.iter().map(|byte| format!("{byte:02x}")).collect();
                drop(listener);
                let mut cmd = Command::new(folder.join("runtime/llama-server.exe"));
                cmd.arg("--model").arg(folder.join(spec.gguf)).args([
                    "--alias",
                    spec.id,
                    "--host",
                    "127.0.0.1",
                    "--port",
                    &port,
                    "--ctx-size",
                    "8192",
                    "--parallel",
                    "1",
                    "--reasoning",
                    "off",
                    "--offline",
                    "--no-ui",
                    "--no-agent",
                    "--cors-origins",
                    "http://127.0.0.1",
                    "--api-key",
                    &key,
                ]);
                match backend {
                    "cpu" => {
                        cmd.args(["--gpu-layers", "0"]);
                    }
                    "vulkan" => {
                        cmd.args(["--device", "Vulkan0", "--gpu-layers", "99"]);
                    }
                    _ => {}
                }
                let child = cmd
                    .creation_flags(0x08000000)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(|e| e.to_string())?;
                *guard = Some(Worker {
                    child,
                    url,
                    key,
                    model_id: spec.id.to_owned(),
                    backend: backend.to_owned(),
                });
            }
            let worker = guard.as_ref().unwrap();
            (worker.url.clone(), worker.key.clone())
        };

        let local_client = Client::builder()
            .no_proxy()
            .connect_timeout(Duration::from_secs(2))
            .build()
            .map_err(|e| e.to_string())?;
        let keep_alive = format!("{}/models", url.as_str());
        for _ in 0..180 {
            if local_client
                .get(&keep_alive)
                .bearer_auth(&key)
                .timeout(Duration::from_secs(1))
                .send()
                .await
                .is_ok_and(|response| response.status().is_success())
            {
                return Ok(Provider {
                    url,
                    key,
                    model: spec.id.into(),
                });
            }
            let running = self
                .worker
                .lock()
                .expect("local worker")
                .as_mut()
                .is_some_and(|w| matches!(w.child.try_wait(), Ok(None)));
            if !running {
                break;
            }
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
        self.stop();
        if let Some(root_dir) = folder.parent() {
            crate::diagnostics::log_event(
                root_dir,
                "ERROR",
                "local_llm",
                &format!("{} (backend={backend}) không khởi động được.", spec.name),
            );
        }
        Err(format!(
            "{} không khởi động được. Thử chọn CPU trong Cài đặt hoặc chọn model nhẹ hơn.",
            spec.name
        ))
    }
}

fn verify_gguf_header(path: &Path) -> Outcome<()> {
    let mut f = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut magic = [0u8; 4];
    f.read_exact(&mut magic)
        .map_err(|_| "Tệp không đủ dữ liệu hoặc không phải định dạng GGUF hợp lệ.".to_owned())?;
    if &magic != b"GGUF" {
        return Err("Tệp đã chọn không phải tệp model GGUF hợp lệ.".into());
    }
    Ok(())
}

async fn download(
    url: &str,
    sha: Option<&str>,
    verify_gguf: bool,
    destination: &Path,
    status: &Channel<String>,
    label: &str,
) -> Outcome<()> {
    let client = Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;
    let response = client
        .get(url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?;
    let total = response.content_length();
    let mut file = tempfile::NamedTempFile::new_in(destination.parent().unwrap())
        .map_err(|e| e.to_string())?;
    let mut data = response.bytes_stream();
    let mut hash = Sha256::new();
    let mut next_report = 0;
    let mut bytes: u64 = 0;
    while let Some(chunk) = data.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        if sha.is_some() {
            hash.update(&chunk);
        }
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        bytes += chunk.len() as u64;
        if bytes >= next_report {
            let msg = if let Some(tot) = total.filter(|&t| t > 0) {
                let pct = ((bytes as f64 / tot as f64) * 100.0).min(100.0) as u32;
                format!(
                    "Đang tải {label} · {} / {} MB ({pct}%)",
                    bytes / 1_000_000,
                    tot / 1_000_000
                )
            } else {
                format!("Đang tải {label} · {} MB", bytes / 1_000_000)
            };
            let _ = status.send(msg);
            next_report = bytes + 16_000_000;
        }
    }
    if let Some(expected_sha) = sha {
        if format!("{:x}", hash.finalize()) != expected_sha {
            return Err(format!("Checksum của {label} không khớp."));
        }
    } else if verify_gguf {
        file.flush().map_err(|e| e.to_string())?;
        verify_gguf_header(file.path())?;
    }
    file.persist(destination).map_err(|e| e.to_string())?;
    Ok(())
}

pub async fn install(
    folder: &Path,
    model_id: &str,
    imported: Option<PathBuf>,
    status: &Channel<String>,
) -> Outcome<()> {
    let spec = find_spec(model_id)
        .ok_or_else(|| format!("Không tìm thấy model cục bộ '{model_id}'."))?;
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let destination = folder.join(spec.gguf);
    if let Some(source) = imported {
        let destination = destination.clone();
        let expected_sha = spec.sha256;
        let name = spec.name;
        let _ = status.send(format!("Đang kiểm tra tệp GGUF cho {name}…"));
        tauri::async_runtime::spawn_blocking(move || -> Outcome<()> {
            verify_gguf_header(&source)?;
            let mut input = fs::File::open(source).map_err(|e| e.to_string())?;
            let mut output = tempfile::NamedTempFile::new_in(destination.parent().unwrap())
                .map_err(|e| e.to_string())?;
            if let Some(sha) = expected_sha {
                let mut hash = Sha256::new();
                std::io::copy(&mut input, &mut hash).map_err(|e| e.to_string())?;
                if format!("{:x}", hash.finalize()) != sha {
                    return Err(format!("Tệp không khớp bản {name} Q4_K_M."));
                }
                input.rewind().map_err(|e| e.to_string())?;
            }
            std::io::copy(&mut input, &mut output).map_err(|e| e.to_string())?;
            output.persist(destination).map_err(|e| e.to_string())?;
            Ok(())
        })
        .await
        .map_err(|e| e.to_string())??;
    } else if !destination.is_file() {
        download(
            spec.url,
            spec.sha256,
            true,
            &destination,
            status,
            spec.name,
        )
        .await?;
    }
    let runtime = folder.join("runtime");
    if !runtime.join("llama-server.exe").is_file() {
        let archive = folder.join("runtime.zip");
        download(
            RUNTIME_URL,
            Some(RUNTIME_SHA),
            false,
            &archive,
            status,
            "llama.cpp runtime",
        )
        .await?;
        let folder = folder.to_owned();
        tauri::async_runtime::spawn_blocking(move || -> Outcome<()> {
            let staging = tempfile::tempdir_in(folder).map_err(|e| e.to_string())?;
            zip::ZipArchive::new(fs::File::open(&archive).map_err(|e| e.to_string())?)
                .and_then(|mut zip| zip.extract(staging.path()))
                .map_err(|e| e.to_string())?;
            fs::rename(staging.path(), runtime).map_err(|e| e.to_string())?;
            let _ = fs::remove_file(archive);
            Ok(())
        })
        .await
        .map_err(|e| e.to_string())??;
    }
    Ok(())
}

pub fn remove_model(folder: &Path, model_id: Option<&str>) -> Outcome<()> {
    if let Some(id) = model_id {
        let spec = find_spec(id)
            .ok_or_else(|| format!("Không tìm thấy model cục bộ '{id}'."))?;
        let file = folder.join(spec.gguf);
        if file.is_file() {
            fs::remove_file(file).map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    if folder.exists() {
        fs::remove_dir_all(folder).map_err(|e| e.to_string())?;
    }
    Ok(())
}

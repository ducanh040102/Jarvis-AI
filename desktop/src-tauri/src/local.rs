use crate::chat::{Outcome, Provider};
use futures_util::StreamExt;
use reqwest::{Client, Url};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Mutex,
    time::Duration,
};
use tauri::ipc::Channel;

pub const MODEL: &str = "qwen3.5-4b";
const GGUF: &str = "Qwen3.5-4B-Q4_K_M.gguf";
const MODEL_SHA: &str = "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4";
const MODEL_URL: &str =
    "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/main/Qwen3.5-4B-Q4_K_M.gguf";
const RUNTIME_URL: &str = "https://github.com/ggml-org/llama.cpp/releases/download/b12651/llama-b12651-bin-win-vulkan-x64.zip";
const RUNTIME_SHA: &str = "e58fa9a137d8046c69334005ad6fb3e904ddc7e56f2a61ad1b844335826ef3f4";

struct Worker {
    child: Child,
    url: Url,
    key: String,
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

pub fn ready(path: &Path) -> bool {
    path.join(GGUF).is_file() && path.join("runtime/llama-server.exe").is_file()
}

impl Local {
    pub fn stop(&self) {
        let _ = self.worker.lock().expect("local worker").take();
    }

    pub async fn provider(
        &self,
        client: &Client,
        folder: &Path,
        backend: &str,
    ) -> Outcome<Provider> {
        if !ready(folder) {
            return Err("Chưa cài gói Qwen trong Cài đặt.".into());
        }
        let (url, key) = {
            let mut guard = self.worker.lock().expect("local worker");
            if guard
                .as_mut()
                .is_some_and(|w| !matches!(w.child.try_wait(), Ok(None)))
            {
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
                cmd.arg("--model").arg(folder.join(GGUF)).args([
                    "--alias",
                    MODEL,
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
                *guard = Some(Worker { child, url, key });
            }
            let worker = guard.as_ref().unwrap();
            (worker.url.clone(), worker.key.clone())
        };
        let keep_alive = format!("{}/models", url.as_str());
        for _ in 0..180 {
            if client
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
                    model: MODEL.into(),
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
        Err("Qwen không khởi động được. Thử chọn CPU trong Cài đặt.".into())
    }
}

async fn download(
    url: &str,
    sha: &str,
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
    let mut file = tempfile::NamedTempFile::new_in(destination.parent().unwrap())
        .map_err(|e| e.to_string())?;
    let mut data = response.bytes_stream();
    let mut hash = Sha256::new();
    let mut next_report = 0;
    let mut bytes = 0;
    while let Some(chunk) = data.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        hash.update(&chunk);
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        bytes += chunk.len();
        if bytes >= next_report {
            let _ = status.send(format!("Đang tải {label} · {} MB", bytes / 1_000_000));
            next_report = bytes + 16_000_000;
        }
    }
    if format!("{:x}", hash.finalize()) != sha {
        return Err(format!("Checksum của {label} không khớp."));
    }
    file.persist(destination).map_err(|e| e.to_string())?;
    Ok(())
}

pub async fn install(
    folder: &Path,
    imported: Option<PathBuf>,
    status: &Channel<String>,
) -> Outcome<()> {
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let destination = folder.join(GGUF);
    if let Some(source) = imported {
        let destination = destination.clone();
        let _ = status.send("Đang kiểm tra model đã có…".into());
        tauri::async_runtime::spawn_blocking(move || -> Outcome<()> {
            let mut input = fs::File::open(source).map_err(|e| e.to_string())?;
            let mut output = tempfile::NamedTempFile::new_in(destination.parent().unwrap())
                .map_err(|e| e.to_string())?;
            let mut hash = Sha256::new();
            std::io::copy(&mut input, &mut hash).map_err(|e| e.to_string())?;
            if format!("{:x}", hash.finalize()) != MODEL_SHA {
                return Err("Tệp không khớp bản Qwen3.5 4B Q4_K_M.".into());
            }
            use std::io::Seek;
            input.rewind().map_err(|e| e.to_string())?;
            std::io::copy(&mut input, &mut output).map_err(|e| e.to_string())?;
            output.persist(destination).map_err(|e| e.to_string())?;
            Ok(())
        })
        .await
        .map_err(|e| e.to_string())??;
    } else if !destination.is_file() {
        download(MODEL_URL, MODEL_SHA, &destination, status, "Qwen").await?;
    }
    let runtime = folder.join("runtime");
    if !runtime.join("llama-server.exe").is_file() {
        let archive = folder.join("runtime.zip");
        download(RUNTIME_URL, RUNTIME_SHA, &archive, status, "llama.cpp").await?;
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

use crate::chat::Outcome;
use futures_util::StreamExt;
use reqwest::{Client, Url};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};
use tauri::ipc::Channel;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_UPDATE_URL: &str =
    "https://api.github.com/repos/ducanh040102/Jarvis-AI/releases/latest";

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DETACHED_PROCESS: u32 = 0x0000_0008;

#[derive(Clone, Debug, Serialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub download_url: String,
    pub sha256: Option<String>,
    pub notes: String,
    pub published_at: String,
    pub asset_name: String,
    pub size_bytes: Option<u64>,
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let clean = raw
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .split(['-', '+'])
        .next()?
        .trim();
    let mut parts = clean.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

pub fn validate_update_url(raw: &str) -> Outcome<Url> {
    let trimmed = raw.trim();
    let url = Url::parse(trimmed).map_err(|_| "URL cập nhật không hợp lệ.".to_owned())?;
    let is_https = url.scheme() == "https";
    let is_local_http = url.scheme() == "http"
        && matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "::1"));
    if !is_https && !is_local_http {
        return Err("URL cập nhật cần dùng HTTPS (hoặc HTTP localhost để thử nghiệm).".into());
    }
    Ok(url)
}

fn extract_sha256_from_text(text: &str) -> Option<String> {
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.contains("sha256") {
            for token in line.split(|c: char| !c.is_ascii_hexdigit()) {
                if token.len() == 64 && token.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Some(token.to_ascii_lowercase());
                }
            }
        }
    }
    None
}

pub fn parse_update_manifest(current_version: &str, val: &Value) -> Outcome<UpdateCheckResult> {
    // Format 1: GitHub Releases API (/releases/latest)
    if let Some(tag) = val.get("tag_name").and_then(Value::as_str) {
        let latest_clean = tag.trim().trim_start_matches(['v', 'V']).to_owned();
        let notes = val
            .get("body")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_owned();
        let published_at = val
            .get("published_at")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_owned();
        let sha256 = extract_sha256_from_text(&notes);

        let mut picked: Option<(String, String, Option<u64>)> = None;
        if let Some(assets) = val.get("assets").and_then(Value::as_array) {
            // Prefer NSIS *-setup.exe installer first, then any .exe asset
            for prefer_setup in [true, false] {
                for asset in assets {
                    let name = asset
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim();
                    let lower = name.to_ascii_lowercase();
                    let matches_ext = if prefer_setup {
                        lower.ends_with("-setup.exe") || lower.ends_with("_setup.exe")
                    } else {
                        lower.ends_with(".exe")
                    };
                    if !matches_ext {
                        continue;
                    }
                    let dl = asset
                        .get("browser_download_url")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim();
                    if !dl.is_empty() && validate_update_url(dl).is_ok() {
                        let size = asset.get("size").and_then(Value::as_u64);
                        picked = Some((dl.to_owned(), name.to_owned(), size));
                        break;
                    }
                }
                if picked.is_some() {
                    break;
                }
            }
        }

        let (download_url, asset_name, size_bytes) = picked.unwrap_or_default();
        let has_update = is_newer_version(current_version, &latest_clean) && !download_url.is_empty();
        return Ok(UpdateCheckResult {
            current_version: current_version.to_owned(),
            latest_version: if latest_clean.is_empty() {
                current_version.to_owned()
            } else {
                latest_clean
            },
            has_update,
            download_url,
            sha256,
            notes,
            published_at,
            asset_name,
            size_bytes,
        });
    }

    // Format 2: Custom JSON manifest ({ version, url, sha256, notes } or Tauri latest.json)
    if let Some(version) = val.get("version").and_then(Value::as_str) {
        let latest_clean = version.trim().trim_start_matches(['v', 'V']).to_owned();
        let url_str = val
            .get("url")
            .and_then(Value::as_str)
            .or_else(|| {
                val.pointer("/platforms/windows-x86_64/url")
                    .and_then(Value::as_str)
            })
            .unwrap_or("")
            .trim()
            .to_owned();
        if !url_str.is_empty() {
            validate_update_url(&url_str)?;
        }
        let sha256 = val
            .get("sha256")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| s.len() == 64);
        let notes = val
            .get("notes")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_owned();
        let published_at = val
            .get("pub_date")
            .or_else(|| val.get("published_at"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_owned();
        let asset_name = url_str
            .rsplit('/')
            .next()
            .unwrap_or("Jarvis-setup.exe")
            .to_owned();
        let size_bytes = val.get("size_bytes").and_then(Value::as_u64);
        let has_update = is_newer_version(current_version, &latest_clean) && !url_str.is_empty();

        return Ok(UpdateCheckResult {
            current_version: current_version.to_owned(),
            latest_version: latest_clean,
            has_update,
            download_url: url_str,
            sha256,
            notes,
            published_at,
            asset_name,
            size_bytes,
        });
    }

    Err("Dữ liệu phản hồi cập nhật không đúng định dạng (GitHub Releases hoặc latest.json).".into())
}

pub async fn check_for_update(
    client: &Client,
    custom_endpoint: &str,
) -> Outcome<UpdateCheckResult> {
    let endpoint = if custom_endpoint.trim().is_empty() {
        DEFAULT_UPDATE_URL
    } else {
        custom_endpoint.trim()
    };
    let url = validate_update_url(endpoint)?;

    let resp = client
        .get(url)
        .header("User-Agent", format!("Jarvis-Desktop/{CURRENT_VERSION}"))
        .header("Accept", "application/vnd.github+json, application/json")
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| format!("Không thể kết nối máy chủ cập nhật: {e}"))?;

    let status = resp.status();
    if status.as_u16() == 404 {
        return Ok(UpdateCheckResult {
            current_version: CURRENT_VERSION.to_owned(),
            latest_version: CURRENT_VERSION.to_owned(),
            has_update: false,
            download_url: String::new(),
            sha256: None,
            notes: "Chưa có bản phát hành (Release) nào trên máy chủ cập nhật.".into(),
            published_at: String::new(),
            asset_name: String::new(),
            size_bytes: None,
        });
    }
    if !status.is_success() {
        return Err(format!("Máy chủ cập nhật trả về mã lỗi HTTP {status}."));
    }

    let val: Value = resp
        .json()
        .await
        .map_err(|e| format!("Phản hồi từ máy chủ cập nhật không phải JSON hợp lệ: {e}"))?;
    parse_update_manifest(CURRENT_VERSION, &val)
}

pub async fn download_update_installer(
    root: &Path,
    download_url: &str,
    expected_sha256: Option<&str>,
    status: &Channel<String>,
) -> Outcome<PathBuf> {
    let url = validate_update_url(download_url)?;
    let updates_dir = root.join("updates");
    fs::create_dir_all(&updates_dir).map_err(|e| e.to_string())?;
    let dest = updates_dir.join("Jarvis-update-setup.exe");

    let client = Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;

    let _ = status.send("Đang kết nối tải bản cập nhật…".into());
    let response = client
        .get(url)
        .header("User-Agent", format!("Jarvis-Desktop/{CURRENT_VERSION}"))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("Tải bản cập nhật thất bại: {e}"))?;

    let total = response.content_length();
    let mut file = tempfile::NamedTempFile::new_in(&updates_dir).map_err(|e| e.to_string())?;
    let mut data = response.bytes_stream();
    let mut hash = Sha256::new();
    let mut bytes: u64 = 0;
    let mut next_report: u64 = 0;

    while let Some(chunk) = data.next().await {
        let chunk = chunk.map_err(|e| format!("Lỗi mạng khi tải bản cập nhật: {e}"))?;
        hash.update(&chunk);
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        bytes += chunk.len() as u64;
        if bytes >= next_report {
            let msg = if let Some(tot) = total.filter(|&t| t > 0) {
                let pct = ((bytes as f64 / tot as f64) * 100.0).min(100.0) as u32;
                format!(
                    "Đang tải bản cập nhật · {:.1} / {:.1} MB ({pct}%)",
                    bytes as f64 / 1_048_576.0,
                    tot as f64 / 1_048_576.0
                )
            } else {
                format!("Đang tải bản cập nhật · {:.1} MB", bytes as f64 / 1_048_576.0)
            };
            let _ = status.send(msg);
            next_report = bytes + 512_000;
        }
    }
    file.flush().map_err(|e| e.to_string())?;

    // Verify Windows PE executable header ("MZ")
    let mut check = fs::File::open(file.path()).map_err(|e| e.to_string())?;
    let mut mz = [0u8; 2];
    check
        .read_exact(&mut mz)
        .map_err(|_| "Tệp cập nhật tải về bị hỏng hoặc rỗng.".to_owned())?;
    if &mz != b"MZ" {
        return Err("Tệp tải về không phải trình cài đặt Windows (.exe) hợp lệ.".into());
    }

    if let Some(expected) = expected_sha256.map(str::trim).filter(|s| !s.is_empty()) {
        let actual = format!("{:x}", hash.finalize());
        if !actual.eq_ignore_ascii_case(expected) {
            return Err("Mã kiểm tra toàn vẹn (SHA-256) của bản cập nhật không khớp.".into());
        }
    }

    let _ = fs::remove_file(&dest);
    file.persist(&dest).map_err(|e| e.error.to_string())?;
    Ok(dest)
}

#[derive(Clone, Debug, Serialize)]
pub struct RecentRelease {
    pub tag: String,
    pub name: String,
    pub published_at: String,
    pub notes: String,
    pub url: String,
}

fn builtin_recent_releases() -> Vec<RecentRelease> {
    vec![
        RecentRelease {
            tag: "v0.1.1".into(),
            name: "Jarvis Desktop v0.1.1".into(),
            published_at: "2026-11-28".into(),
            notes: "- Quét & chọn tệp .exe kiểu Playnite (kèm icon thật, sửa tên trực tiếp, lọc thông minh).\n- Đồng bộ Cargo.lock và package-lock.json trong bump-version.ps1.".into(),
            url: "https://github.com/ducanh040102/Jarvis-AI/releases/tag/v0.1.1".into(),
        },
        RecentRelease {
            tag: "v0.1.0".into(),
            name: "Jarvis Desktop v0.1.0".into(),
            published_at: "2026-11-28".into(),
            notes: "- Onboarding Wizard 3 bước cho máy sạch.\n- Giọng đọc tiếng Việt Piper Standalone (Zero-Setup), Cloud TTS & Whisper GPU Vulkan.\n- Xuất báo cáo chẩn đoán 1-click & GitHub Actions Release tự động.".into(),
            url: "https://github.com/ducanh040102/Jarvis-AI/releases/tag/v0.1.0".into(),
        },
    ]
}

pub async fn fetch_recent_releases(client: &Client) -> Vec<RecentRelease> {
    let url = "https://api.github.com/repos/ducanh040102/Jarvis-AI/releases?per_page=5";
    let Ok(resp) = client
        .get(url)
        .header("User-Agent", format!("Jarvis-Desktop/{CURRENT_VERSION}"))
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(8))
        .send()
        .await
    else {
        return builtin_recent_releases();
    };
    if !resp.status().is_success() {
        return builtin_recent_releases();
    }
    let Ok(list) = resp.json::<Vec<Value>>().await else {
        return builtin_recent_releases();
    };
    let parsed: Vec<RecentRelease> = list
        .into_iter()
        .filter_map(|item| {
            let tag = item.get("tag_name").and_then(Value::as_str)?.trim().to_owned();
            if tag.is_empty() {
                return None;
            }
            let name = item
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(&tag)
                .to_owned();
            let published_at = item
                .get("published_at")
                .and_then(Value::as_str)
                .map(|s| s.chars().take(10).collect())
                .unwrap_or_default();
            let notes = item
                .get("body")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_owned();
            let url = item
                .get("html_url")
                .and_then(Value::as_str)
                .unwrap_or("https://github.com/ducanh040102/Jarvis-AI/releases")
                .to_owned();
            Some(RecentRelease {
                tag,
                name,
                published_at,
                notes,
                url,
            })
        })
        .collect();
    if parsed.is_empty() {
        builtin_recent_releases()
    } else {
        parsed
    }
}

pub fn launch_silent_installer_and_relaunch(installer_path: &Path) -> Outcome<()> {
    let pid = std::process::id();
    let current_exe = std::env::current_exe().unwrap_or_default();
    let installer_escaped = installer_path.to_string_lossy().replace('\'', "''");
    let exe_escaped = current_exe.to_string_lossy().replace('\'', "''");

    // Detached trampoline: wait for current Jarvis process to exit -> run NSIS /S silently -> relaunch updated app
    let script = format!(
        "$p = Get-Process -Id {pid} -ErrorAction SilentlyContinue; \
         if ($p) {{ $p.WaitForExit(15000) | Out-Null }}; \
         Start-Sleep -Milliseconds 400; \
         Start-Process -FilePath '{installer_escaped}' -ArgumentList '/S' -Wait; \
         Start-Sleep -Milliseconds 600; \
         $installed = Join-Path $env:LOCALAPPDATA 'Jarvis\\jarvis-desktop.exe'; \
         if (Test-Path $installed) {{ Start-Process -FilePath $installed }} \
         elseif ('{exe_escaped}' -and (Test-Path '{exe_escaped}')) {{ Start-Process -FilePath '{exe_escaped}' }}"
    );

    Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
        .spawn()
        .map_err(|e| format!("Không khởi chạy được trình cập nhật: {e}"))?;

    Ok(())
}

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
pub const FALLBACK_UPDATE_URL: &str =
    "https://github.com/ducanh040102/Jarvis-AI/releases/latest/download/latest.json";

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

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

fn extract_asset_sha256(asset: &Value) -> Option<String> {
    let raw = asset.get("digest").and_then(Value::as_str)?.trim();
    let hex = raw
        .strip_prefix("sha256:")
        .or_else(|| raw.strip_prefix("SHA256:"))
        .unwrap_or(raw)
        .trim();
    if hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(hex.to_ascii_lowercase())
    } else {
        None
    }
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
        let mut sha256 = extract_sha256_from_text(&notes);

        let mut picked: Option<(String, String, Option<u64>, Option<String>)> = None;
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
                        picked = Some((
                            dl.to_owned(),
                            name.to_owned(),
                            size,
                            extract_asset_sha256(asset),
                        ));
                        break;
                    }
                }
                if picked.is_some() {
                    break;
                }
            }
        }

        let (download_url, asset_name, size_bytes, asset_sha) = picked.unwrap_or_default();
        if sha256.is_none() {
            sha256 = asset_sha;
        }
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

pub fn parse_update_json_str(current_version: &str, raw: &str) -> Outcome<UpdateCheckResult> {
    let clean = raw.trim_start_matches('\u{feff}').trim();
    let val: Value = serde_json::from_str(clean)
        .map_err(|e| format!("Phản hồi từ máy chủ cập nhật không phải JSON hợp lệ: {e}"))?;
    parse_update_manifest(current_version, &val)
}

async fn fetch_update_endpoint(client: &Client, url: Url) -> Result<UpdateCheckResult, (Option<u16>, String)> {
    let resp = client
        .get(url)
        .header("User-Agent", format!("Jarvis-Desktop/{CURRENT_VERSION}"))
        .header("Accept", "application/vnd.github+json, application/json")
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| (None, format!("Không thể kết nối máy chủ cập nhật: {e}")))?;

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
        return Err((
            Some(status.as_u16()),
            format!("Máy chủ cập nhật trả về mã lỗi HTTP {status}."),
        ));
    }

    let body = resp
        .text()
        .await
        .map_err(|e| (None, format!("Không đọc được phản hồi từ máy chủ cập nhật: {e}")))?;
    parse_update_json_str(CURRENT_VERSION, &body).map_err(|e| (None, e))
}

pub async fn check_for_update(
    client: &Client,
    custom_endpoint: &str,
) -> Outcome<UpdateCheckResult> {
    let using_default = custom_endpoint.trim().is_empty();
    let endpoint = if using_default {
        DEFAULT_UPDATE_URL
    } else {
        custom_endpoint.trim()
    };
    let url = validate_update_url(endpoint)?;

    match fetch_update_endpoint(client, url).await {
        Ok(res) => Ok(res),
        Err((code, err)) => {
            if using_default && matches!(code, Some(403 | 429) | None) {
                if let Ok(fallback_url) = validate_update_url(FALLBACK_UPDATE_URL) {
                    if let Ok(res) = fetch_update_endpoint(client, fallback_url).await {
                        return Ok(res);
                    }
                }
            }
            Err(err)
        }
    }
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
        .redirect(reqwest::redirect::Policy::limited(10))
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(120))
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

fn ps_single_quote(s: &str) -> String {
    s.replace('\'', "''")
}

pub fn is_dev_build_exe(exe_path: &Path) -> bool {
    let parts: Vec<String> = exe_path
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase())
        .collect();
    parts.windows(2).any(|w| {
        w[0] == "target" && matches!(w[1].as_str(), "debug" | "release")
    })
}

pub fn detect_install_dir(current_exe: &Path) -> Option<PathBuf> {
    if current_exe.as_os_str().is_empty() || is_dev_build_exe(current_exe) {
        return None;
    }
    current_exe
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
}

pub fn build_update_trampoline_script(
    pid: u32,
    installer_path: &Path,
    install_dir: Option<&Path>,
    current_exe: &Path,
    log_path: &Path,
) -> String {
    let installer_q = ps_single_quote(&installer_path.to_string_lossy());
    let install_dir_q = ps_single_quote(
        &install_dir
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default(),
    );
    let exe_q = ps_single_quote(&current_exe.to_string_lossy());
    let log_q = ps_single_quote(&log_path.to_string_lossy());

    format!(
        "$ErrorActionPreference = 'Continue'\r\n\
$TargetPid = {pid}\r\n\
$InstallerPath = '{installer_q}'\r\n\
$InstallDir = '{install_dir_q}'\r\n\
$CurrentExe = '{exe_q}'\r\n\
$LogPath = '{log_q}'\r\n\
function Write-Log([string]$msg) {{\r\n\
  try {{\r\n\
    $ts = Get-Date -Format 'yyyy-MM-dd HH:mm:ss.fff'\r\n\
    Add-Content -Path $LogPath -Value \"[$ts] $msg\" -Encoding UTF8\r\n\
  }} catch {{}}\r\n\
}}\r\n\
Set-Content -Path $LogPath -Value '' -Encoding UTF8 -ErrorAction SilentlyContinue\r\n\
Write-Log \"Updater trampoline started (PID=$TargetPid)\"\r\n\
$p = Get-Process -Id $TargetPid -ErrorAction SilentlyContinue\r\n\
if ($p) {{\r\n\
  if (-not $p.WaitForExit(15000)) {{\r\n\
    Write-Log \"Process $TargetPid did not exit within 15s; forcing stop.\"\r\n\
    Stop-Process -Id $TargetPid -Force -ErrorAction SilentlyContinue\r\n\
    Start-Sleep -Milliseconds 600\r\n\
  }}\r\n\
}}\r\n\
Start-Sleep -Milliseconds 500\r\n\
$targetDir = $InstallDir.Trim().Trim('\"').TrimEnd('\\')\r\n\
if (-not $targetDir) {{\r\n\
  try {{\r\n\
    $reg = Get-ItemProperty 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Jarvis' -ErrorAction SilentlyContinue\r\n\
    if ($reg -and $reg.InstallLocation) {{\r\n\
      $targetDir = ([string]$reg.InstallLocation).Trim().Trim('\"').TrimEnd('\\')\r\n\
    }}\r\n\
  }} catch {{}}\r\n\
}}\r\n\
if (-not $targetDir) {{\r\n\
  $targetDir = Join-Path $env:LOCALAPPDATA 'Jarvis'\r\n\
}}\r\n\
for ($i = 0; $i -lt 10; $i++) {{\r\n\
  $locks = @(Get-Process -Name 'jarvis-desktop' -ErrorAction SilentlyContinue | Where-Object {{\r\n\
    $_.Path -and $_.Path.StartsWith($targetDir, [System.StringComparison]::OrdinalIgnoreCase)\r\n\
  }})\r\n\
  if ($locks.Count -eq 0) {{ break }}\r\n\
  if ($i -ge 5) {{\r\n\
    Write-Log \"Stopping remaining jarvis-desktop process in $targetDir\"\r\n\
    $locks | ForEach-Object {{ Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue }}\r\n\
  }}\r\n\
  Start-Sleep -Milliseconds 400\r\n\
}}\r\n\
$exitCode = -1\r\n\
try {{\r\n\
  $psi = New-Object System.Diagnostics.ProcessStartInfo\r\n\
  $psi.FileName = $InstallerPath\r\n\
  $psi.Arguments = if ($targetDir) {{ \"/S /D=$targetDir\" }} else {{ '/S' }}\r\n\
  $psi.UseShellExecute = $false\r\n\
  $psi.CreateNoWindow = $true\r\n\
  Write-Log \"Running installer: $($psi.FileName) $($psi.Arguments)\"\r\n\
  $proc = [System.Diagnostics.Process]::Start($psi)\r\n\
  if ($proc) {{\r\n\
    $proc.WaitForExit()\r\n\
    $exitCode = $proc.ExitCode\r\n\
  }}\r\n\
  Write-Log \"Silent installer exited with code $exitCode\"\r\n\
}} catch {{\r\n\
  Write-Log \"Silent installer launch error: $_\"\r\n\
}}\r\n\
if ($exitCode -ne 0) {{\r\n\
  Write-Log \"Silent install failed (code=$exitCode); falling back to interactive installer.\"\r\n\
  try {{\r\n\
    $fb = Start-Process -FilePath $InstallerPath -PassThru -Wait\r\n\
    if ($fb) {{ Write-Log \"Interactive installer exited with code $($fb.ExitCode)\" }}\r\n\
  }} catch {{\r\n\
    Write-Log \"Interactive installer fallback failed: $_\"\r\n\
  }}\r\n\
}}\r\n\
Start-Sleep -Milliseconds 600\r\n\
$candidates = @()\r\n\
if ($targetDir) {{ $candidates += (Join-Path $targetDir 'jarvis-desktop.exe') }}\r\n\
if ($CurrentExe) {{ $candidates += $CurrentExe }}\r\n\
$candidates += (Join-Path $env:LOCALAPPDATA 'Jarvis\\jarvis-desktop.exe')\r\n\
foreach ($exe in ($candidates | Select-Object -Unique)) {{\r\n\
  if ($exe -and (Test-Path $exe)) {{\r\n\
    Write-Log \"Relaunching Jarvis: $exe\"\r\n\
    Start-Process -FilePath $exe\r\n\
    break\r\n\
  }}\r\n\
}}\r\n"
    )
}

pub fn launch_silent_installer_and_relaunch(installer_path: &Path) -> Outcome<()> {
    let pid = std::process::id();
    let current_exe = std::env::current_exe().unwrap_or_default();
    let install_dir = detect_install_dir(&current_exe);
    let updates_dir = installer_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(std::env::temp_dir);
    fs::create_dir_all(&updates_dir).map_err(|e| format!("Không tạo được thư mục cập nhật: {e}"))?;

    let script_path = updates_dir.join("apply-update.ps1");
    let log_path = updates_dir.join("updater.log");
    let script = build_update_trampoline_script(
        pid,
        installer_path,
        install_dir.as_deref(),
        &current_exe,
        &log_path,
    );

    let mut file = fs::File::create(&script_path)
        .map_err(|e| format!("Không tạo được script cập nhật: {e}"))?;
    // Write UTF-8 BOM so Windows PowerShell 5.1 reads Unicode paths correctly.
    file.write_all(b"\xEF\xBB\xBF")
        .and_then(|_| file.write_all(script.as_bytes()))
        .and_then(|_| file.flush())
        .map_err(|e| format!("Không ghi được script cập nhật: {e}"))?;

    Command::new("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
            script_path.to_string_lossy().as_ref(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Không khởi chạy được trình cập nhật: {e}"))?;

    Ok(())
}

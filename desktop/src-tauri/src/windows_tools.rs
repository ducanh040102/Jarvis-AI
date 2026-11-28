use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{SystemTime, UNIX_EPOCH},
};
use sysinfo::{Disks, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use windows::{
    core::{GUID, HSTRING, Interface, BOOL, PCWSTR},
    Win32::{
        Foundation::{HWND, LPARAM},
        Graphics::Gdi::{
            BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
            HBITMAP, ReleaseDC, SelectObject, SRCCOPY,
        },
        Media::Audio::{
            eMultimedia, eRender, Endpoints::IAudioEndpointVolume, IAudioSessionControl2,
            IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
        },
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
            },
            Threading::GetCurrentThreadId,
        },
        UI::{
            Input::KeyboardAndMouse::{keybd_event, KEYEVENTF_KEYUP},
            Shell::{SHGetFileInfoW, ShellExecuteW, SHFILEINFOW, SHGFI_ICON, SHGFI_SMALLICON},
            WindowsAndMessaging::{
                BringWindowToTop, DestroyIcon, DrawIconEx, EnumWindows, GetForegroundWindow,
                GetSystemMetrics, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic,
                IsWindowVisible, SetForegroundWindow, ShowWindow, DI_NORMAL, SM_CXVIRTUALSCREEN,
                SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_RESTORE,
                SW_SHOWNORMAL,
            },
        },
    },
};

#[derive(Debug, Serialize, Deserialize)]
pub enum Operation {
    Volume {
        percent: Option<u8>,
        delta: Option<i16>,
        mute: Option<bool>,
        app: Option<String>,
    },
    Launch {
        app: String,
        path: String,
    },
    Hardware,
    Diagnose {
        minutes: u32,
    },
    Url {
        url: String,
    },
    Search {
        platform: String,
        query: String,
    },
    Screenshot,
    Media {
        action: String,
    },
    GameCapture {
        action: String,
        recorder: String,
    },
    OpenFolder {
        target: String,
        allowed: Vec<PathBuf>,
    },
}

pub fn execute(operation: Operation) -> Result<Value, String> {
    match operation {
        Operation::Volume {
            percent,
            delta,
            mute,
            app,
        } => volume(percent, delta, mute, app),
        Operation::Hardware => hardware(),
        Operation::Diagnose { minutes } => crate::assistant::diagnose_windows(minutes),
        Operation::Launch { app, path } => launch(app, &path),
        Operation::Screenshot => screenshot(),
        Operation::Media { action } => media_control(&action),
        Operation::Search { platform, query } => open_search(&platform, &query),
        Operation::GameCapture { action, recorder } => game_capture(&action, &recorder),
        Operation::OpenFolder { target, allowed } => open_folder(&target, &allowed),
        Operation::Url { url } => open_shell_target(&url, "URL"),
    }
}

fn open_shell_target(target_str: &str, kind: &str) -> Result<Value, String> {
    let target = HSTRING::from(target_str);
    let result = unsafe {
        ShellExecuteW(
            None,
            &HSTRING::from("open"),
            &target,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize <= 32 {
        return Err(format!("Windows không mở được {kind}."));
    }
    Ok(json!({"target": target_str, "action": "opened"}))
}

fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 3);
    for b in input.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn open_search(platform: &str, query: &str) -> Result<Value, String> {
    let encoded = url_encode(query.trim());
    let url = match platform {
        "youtube" => format!("https://www.youtube.com/results?search_query={encoded}"),
        "spotify" => format!("https://open.spotify.com/search/{}", encoded.replace('+', "%20")),
        "github" => format!("https://github.com/search?q={encoded}"),
        _ => format!("https://www.google.com/search?q={encoded}"),
    };
    open_shell_target(&url, "trang tìm kiếm")?;
    Ok(json!({"platform": platform, "query": query.trim(), "url": url, "action": "opened"}))
}

fn strip_verbatim_prefix(path: &Path) -> String {
    let raw = path.to_string_lossy();
    raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_owned()
}

fn is_folder_allowed(canon: &Path, allowed: &[PathBuf]) -> bool {
    let cand = strip_verbatim_prefix(canon).to_lowercase();
    allowed.iter().any(|root| {
        let resolved_root = root.canonicalize().unwrap_or_else(|_| root.clone());
        let mut root_str = strip_verbatim_prefix(&resolved_root).to_lowercase();
        if cand == root_str {
            return true;
        }
        if !root_str.ends_with('\\') {
            root_str.push('\\');
        }
        cand.starts_with(&root_str)
    })
}

fn open_folder(target: &str, allowed: &[PathBuf]) -> Result<Value, String> {
    let user = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .ok_or("Không tìm thấy thư mục người dùng.")?;
    let lower = target.trim().to_lowercase();
    let folder = match lower.as_str() {
        "downloads" | "tải xuống" | "tai xuong" => user.join("Downloads"),
        "screenshots" | "ảnh chụp màn hình" => user.join("Pictures").join("Screenshots"),
        "pictures" | "hình ảnh" => user.join("Pictures"),
        "documents" | "tài liệu" => user.join("Documents"),
        "desktop" | "màn hình chính" => user.join("Desktop"),
        _ => {
            let candidate = PathBuf::from(target.trim());
            let canon = candidate
                .canonicalize()
                .map_err(|_| "Không tìm thấy thư mục được yêu cầu.")?;
            if !is_folder_allowed(&canon, allowed) {
                return Err("Thư mục này chưa được cấp quyền trong Workspace.".into());
            }
            PathBuf::from(strip_verbatim_prefix(&canon))
        }
    };
    let _ = fs::create_dir_all(&folder);
    open_shell_target(&strip_verbatim_prefix(&folder), "thư mục")
}

fn send_key_chord(keys: &[u8]) {
    unsafe {
        for &vk in keys {
            keybd_event(vk, 0, Default::default(), 0);
        }
        for &vk in keys.iter().rev() {
            keybd_event(vk, 0, KEYEVENTF_KEYUP, 0);
        }
    }
}

fn game_capture(action: &str, recorder: &str) -> Result<Value, String> {
    // VK_LWIN=0x5B, VK_MENU(Alt)=0x12, VK_CONTROL=0x11, VK_SHIFT=0x10
    let chord: Vec<u8> = match (recorder, action) {
        ("adrenalin", "save_highlight") => vec![0x11, 0x10, b'S'],
        ("adrenalin", "toggle_recording") => vec![0x11, 0x10, b'E'],
        ("obs", "save_highlight") => vec![0x11, 0x10, b'R'],
        ("obs", "toggle_recording") => vec![0x11, 0x10, 0x78], // Ctrl+Shift+F9
        (_, "save_highlight") => vec![0x5B, 0x12, b'G'],       // Win+Alt+G (Xbox Game Bar)
        (_, "toggle_recording") => vec![0x5B, 0x12, b'R'],     // Win+Alt+R (Xbox Game Bar)
        _ => return Err("Hành động quay/lưu game không hợp lệ.".into()),
    };
    send_key_chord(&chord);
    Ok(json!({"recorder": recorder, "action": action, "status": "triggered"}))
}

pub fn discover_installed_apps() -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let env_path = |key: &str| std::env::var_os(key).map(PathBuf::from);
    let pf = env_path("ProgramFiles").unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    let pfx86 = env_path("ProgramFiles(x86)")
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"));
    let local = env_path("LOCALAPPDATA").unwrap_or_default();
    let roaming = env_path("APPDATA").unwrap_or_default();
    let sysroot = env_path("SystemRoot").unwrap_or_else(|| PathBuf::from(r"C:\Windows"));

    let candidates: &[(&str, Vec<PathBuf>)] = &[
        (
            "Firefox",
            vec![
                pf.join(r"Mozilla Firefox\firefox.exe"),
                pfx86.join(r"Mozilla Firefox\firefox.exe"),
                local.join(r"Mozilla Firefox\firefox.exe"),
            ],
        ),
        (
            "Chrome",
            vec![
                pf.join(r"Google\Chrome\Application\chrome.exe"),
                pfx86.join(r"Google\Chrome\Application\chrome.exe"),
                local.join(r"Google\Chrome\Application\chrome.exe"),
            ],
        ),
        (
            "Edge",
            vec![
                pfx86.join(r"Microsoft\Edge\Application\msedge.exe"),
                pf.join(r"Microsoft\Edge\Application\msedge.exe"),
            ],
        ),
        (
            "Brave",
            vec![
                pf.join(r"BraveSoftware\Brave-Browser\Application\brave.exe"),
                local.join(r"BraveSoftware\Brave-Browser\Application\brave.exe"),
            ],
        ),
        (
            "Spotify",
            vec![
                roaming.join(r"Spotify\Spotify.exe"),
                local.join(r"Microsoft\WindowsApps\Spotify.exe"),
            ],
        ),
        (
            "VS Code",
            vec![
                local.join(r"Programs\Microsoft VS Code\Code.exe"),
                pf.join(r"Microsoft VS Code\Code.exe"),
            ],
        ),
        (
            "VLC",
            vec![
                pf.join(r"VideoLAN\VLC\vlc.exe"),
                pfx86.join(r"VideoLAN\VLC\vlc.exe"),
            ],
        ),
        (
            "OBS",
            vec![pf.join(r"obs-studio\bin\64bit\obs64.exe")],
        ),
        (
            "Steam",
            vec![
                pfx86.join(r"Steam\steam.exe"),
                pf.join(r"Steam\steam.exe"),
            ],
        ),
        (
            "Zalo",
            vec![local.join(r"Programs\Zalo\Zalo.exe")],
        ),
        (
            "Telegram",
            vec![roaming.join(r"Telegram Desktop\Telegram.exe")],
        ),
        (
            "Cốc Cốc",
            vec![
                local.join(r"CocCoc\Browser\Application\browser.exe"),
                pf.join(r"CocCoc\Browser\Application\browser.exe"),
                pfx86.join(r"CocCoc\Browser\Application\browser.exe"),
            ],
        ),
        (
            "Cursor",
            vec![local.join(r"Programs\cursor\Cursor.exe")],
        ),
        (
            "Notion",
            vec![local.join(r"Programs\Notion\Notion.exe")],
        ),
        (
            "Postman",
            vec![local.join(r"Postman\Postman.exe")],
        ),
        (
            "UniKey",
            vec![
                pf.join(r"UniKey\UniKeyNT.exe"),
                pfx86.join(r"UniKey\UniKeyNT.exe"),
            ],
        ),
        (
            "EVKey",
            vec![pf.join(r"EVKey\EVKey64.exe")],
        ),
        (
            "7-Zip",
            vec![pf.join(r"7-Zip\7zFM.exe"), pfx86.join(r"7-Zip\7zFM.exe")],
        ),
        (
            "WinRAR",
            vec![pf.join(r"WinRAR\WinRAR.exe"), pfx86.join(r"WinRAR\WinRAR.exe")],
        ),
        (
            "Notepad++",
            vec![
                pf.join(r"Notepad++\notepad++.exe"),
                pfx86.join(r"Notepad++\notepad++.exe"),
            ],
        ),
        (
            "Windows Terminal",
            vec![local.join(r"Microsoft\WindowsApps\wt.exe")],
        ),
        ("Notepad", vec![sysroot.join(r"System32\notepad.exe")]),
        ("Calculator", vec![sysroot.join(r"System32\calc.exe")]),
        ("Task Manager", vec![sysroot.join(r"System32\Taskmgr.exe")]),
        ("File Explorer", vec![sysroot.join("explorer.exe")]),
    ];

    for (name, paths) in candidates {
        if let Some(hit) = paths
            .iter()
            .find(|p| p.is_file() || p.symlink_metadata().is_ok())
        {
            found.insert((*name).to_owned(), hit.to_string_lossy().into_owned());
        }
    }

    // Discord installs under versioned %LOCALAPPDATA%\Discord\app-*\Discord.exe
    let discord_root = local.join("Discord");
    if let Ok(entries) = fs::read_dir(discord_root) {
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_dir()
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("app-"))
            })
            .collect();
        versions.sort();
        if let Some(latest) = versions.into_iter().rev().find(|dir| dir.join("Discord.exe").is_file()) {
            found.insert(
                "Discord".into(),
                latest.join("Discord.exe").to_string_lossy().into_owned(),
            );
        }
    }

    found
}

fn is_ignored_app_entry(name: &str, path: &Path) -> bool {
    let n = name.to_lowercase();
    let p = path.to_string_lossy().to_lowercase();
    const SKIP: &[&str] = &[
        "uninstall",
        "uninst",
        "unins0",
        "gỡ cài",
        "setup",
        "installer",
        "update",
        "updater",
        "crashreport",
        "crashpad",
        "bugreport",
        "helper",
        "readme",
        "help",
        "manual",
        "documentation",
        "license",
        "vcredist",
        "dxsetup",
        "dotnet",
        "webview2",
        "subprocess",
        "elevate",
        "cmmgr32",
        "fsquirt",
        "iediag",
        "migwiz",
        "msiexec",
        "rundll32",
        "regsvr32",
    ];
    SKIP.iter().any(|kw| n.contains(kw) || p.contains(kw))
}

fn is_ignored_scan_dir(dir_name: &str) -> bool {
    let d = dir_name.to_lowercase();
    matches!(
        d.as_str(),
        "node_modules"
            | ".git"
            | ".venv"
            | "venv"
            | "__pycache__"
            | "temp"
            | "tmp"
            | "cache"
            | "logs"
            | "log"
            | "_commonredist"
            | "redist"
            | "directx"
            | "installer"
            | "installers"
            | "crashreporter"
            | "locales"
            | "swiftshader"
            | "windows"
            | "$recycle.bin"
            | "system volume information"
    )
}

fn friendly_exe_name(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("App")
        .trim();
    let lower = stem.to_lowercase();
    match lower.as_str() {
        "devenv" => "Visual Studio".into(),
        "7zfm" => "7-Zip".into(),
        "winword" => "Microsoft Word".into(),
        "excel" => "Microsoft Excel".into(),
        "powerpnt" => "Microsoft PowerPoint".into(),
        "outlook" => "Microsoft Outlook".into(),
        "obs64" => "OBS".into(),
        "code" => "VS Code".into(),
        "wt" => "Windows Terminal".into(),
        "app" | "client" | "game" | "launcher" | "start" | "main" => {
            if let Some(parent) = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .map(str::trim)
                .filter(|n| !n.is_empty() && !matches!(n.to_lowercase().as_str(), "bin" | "win64" | "x64" | "release"))
            {
                return parent.chars().take(80).collect();
            }
            let mut chars = stem.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => "App".into(),
            }
        }
        _ => {
            let mut chars = stem.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => "App".into(),
            }
        }
    }
}

pub fn scan_apps_in_folder(folder: &Path) -> Result<BTreeMap<String, String>, String> {
    let root = folder
        .canonicalize()
        .map_err(|_| "Không mở được thư mục đã chọn.".to_owned())?;
    if !root.is_dir() {
        return Err("Đường dẫn đã chọn không phải là thư mục.".into());
    }

    let mut found = BTreeMap::new();
    let mut seen_paths = std::collections::HashSet::new();
    let mut stack = vec![(root, 0usize)];
    const MAX_DEPTH: usize = 4;
    const MAX_RESULTS: usize = 120;

    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if found.len() >= MAX_RESULTS {
                return Ok(found);
            }
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.is_dir() {
                if depth < MAX_DEPTH {
                    let skip = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(is_ignored_scan_dir);
                    if !skip {
                        stack.push((path, depth + 1));
                    }
                }
                continue;
            }
            if !meta.is_file()
                || !path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
            {
                continue;
            }
            let raw_name = friendly_exe_name(&path);
            let clean_name: String = raw_name.trim().chars().take(80).collect();
            if clean_name.is_empty() || is_ignored_app_entry(&clean_name, &path) {
                continue;
            }
            let path_str = path.to_string_lossy().into_owned();
            let clean_str = path_str.strip_prefix(r"\\?\").unwrap_or(&path_str).to_owned();
            let key_path = clean_str.to_lowercase();
            if seen_paths.contains(&key_path) || found.contains_key(&clean_name) {
                continue;
            }
            seen_paths.insert(key_path);
            found.insert(clean_name, clean_str);
        }
    }

    Ok(found)
}

#[derive(Clone, Debug, Serialize)]
pub struct ScannedAppCandidate {
    pub name: String,
    pub path: String,
    pub icon_data_url: Option<String>,
    pub recommended: bool,
}

fn candidate_display_name(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("App")
        .trim();
    let lower = stem.to_lowercase();
    match lower.as_str() {
        "devenv" => "Visual Studio".into(),
        "7zfm" => "7-Zip".into(),
        "winword" => "Microsoft Word".into(),
        "excel" => "Microsoft Excel".into(),
        "powerpnt" => "Microsoft PowerPoint".into(),
        "outlook" => "Microsoft Outlook".into(),
        "obs64" => "OBS Studio".into(),
        "code" => "VS Code".into(),
        "wt" => "Windows Terminal".into(),
        _ => {
            let mut chars = stem.chars();
            match chars.next() {
                Some(first) => {
                    let titled = first.to_uppercase().collect::<String>() + chars.as_str();
                    titled.chars().take(80).collect()
                }
                None => "App".into(),
            }
        }
    }
}

fn extract_exe_icon_data_url(exe_path: &Path) -> Option<String> {
    use windows::Win32::Graphics::Gdi::{
        CreateDIBSection, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };

    #[repr(C)]
    struct GdiplusStartupInput {
        gdiplus_version: u32,
        debug_event_callback: usize,
        suppress_background_thread: i32,
        suppress_external_codecs: i32,
    }
    #[link(name = "gdiplus")]
    extern "system" {
        fn GdiplusStartup(
            token: *mut usize,
            input: *const GdiplusStartupInput,
            output: *mut usize,
        ) -> i32;
        fn GdiplusShutdown(token: usize);
        fn GdipCreateBitmapFromScan0(
            width: i32,
            height: i32,
            stride: i32,
            format: i32,
            scan0: *mut u8,
            bitmap: *mut isize,
        ) -> i32;
        fn GdipSaveImageToStream(
            image: isize,
            stream: *mut std::ffi::c_void,
            clsid_encoder: *const GUID,
            encoder_params: usize,
        ) -> i32;
        fn GdipDisposeImage(image: isize) -> i32;
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CreateStreamOnHGlobal(
            hglobal: isize,
            delete_on_release: i32,
            ppstm: *mut *mut std::ffi::c_void,
        ) -> i32;
        fn GetHGlobalFromStream(
            pstm: *mut std::ffi::c_void,
            phglobal: *mut isize,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalLock(hmem: isize) -> *mut u8;
        fn GlobalUnlock(hmem: isize) -> i32;
        fn GlobalSize(hmem: isize) -> usize;
    }

    const ICON_SIZE: i32 = 20;
    const PIXEL_FORMAT_32BPP_ARGB: i32 = 0x26200A;

    unsafe {
        let wide_path = HSTRING::from(exe_path.as_os_str());
        let mut sfi = SHFILEINFOW::default();
        let res = SHGetFileInfoW(
            &wide_path,
            Default::default(),
            Some(&mut sfi),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_SMALLICON,
        );
        if res == 0 || sfi.hIcon.is_invalid() {
            return None;
        }

        struct IconGuard(windows::Win32::UI::WindowsAndMessaging::HICON);
        impl Drop for IconGuard {
            fn drop(&mut self) {
                unsafe {
                    let _ = DestroyIcon(self.0);
                }
            }
        }
        let _icon_guard = IconGuard(sfi.hIcon);

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: ICON_SIZE,
                biHeight: -ICON_SIZE, // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        let screen_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        let hbm = CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0)
            .ok()?;
        if hbm.is_invalid() || bits_ptr.is_null() {
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
            return None;
        }
        std::ptr::write_bytes(bits_ptr, 0, (ICON_SIZE * ICON_SIZE * 4) as usize);
        let old = SelectObject(mem_dc, hbm.into());
        let drawn = DrawIconEx(mem_dc, 0, 0, sfi.hIcon, ICON_SIZE, ICON_SIZE, 0, None, DI_NORMAL)
            .is_ok();
        let _ = SelectObject(mem_dc, old);
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);

        let mut out_url: Option<String> = None;
        if drawn {
            let raw_pixels = std::slice::from_raw_parts_mut(
                bits_ptr as *mut u8,
                (ICON_SIZE * ICON_SIZE * 4) as usize,
            );
            // If icon mask left alpha=0 on opaque pixels (some legacy 24bpp icons), recover non-black alpha
            let any_alpha = raw_pixels.chunks_exact(4).any(|px| px[3] != 0);
            if !any_alpha {
                for px in raw_pixels.chunks_exact_mut(4) {
                    if px[0] != 0 || px[1] != 0 || px[2] != 0 {
                        px[3] = 255;
                    }
                }
            }

            let mut token = 0usize;
            let input = GdiplusStartupInput {
                gdiplus_version: 1,
                debug_event_callback: 0,
                suppress_background_thread: 0,
                suppress_external_codecs: 0,
            };
            if GdiplusStartup(&mut token, &input, std::ptr::null_mut()) == 0 {
                let mut gp_bmp = 0isize;
                if GdipCreateBitmapFromScan0(
                    ICON_SIZE,
                    ICON_SIZE,
                    ICON_SIZE * 4,
                    PIXEL_FORMAT_32BPP_ARGB,
                    bits_ptr as *mut u8,
                    &mut gp_bmp,
                ) == 0
                    && gp_bmp != 0
                {
                    let mut stream: *mut std::ffi::c_void = std::ptr::null_mut();
                    if CreateStreamOnHGlobal(0, 1, &mut stream) == 0 && !stream.is_null() {
                        let png_clsid = GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
                        if GdipSaveImageToStream(gp_bmp, stream, &png_clsid, 0) == 0 {
                            let mut hmem = 0isize;
                            if GetHGlobalFromStream(stream, &mut hmem) == 0 && hmem != 0 {
                                let size = GlobalSize(hmem);
                                let data_ptr = GlobalLock(hmem);
                                if !data_ptr.is_null() && size > 0 {
                                    let png_bytes = std::slice::from_raw_parts(data_ptr, size);
                                    out_url = Some(format!(
                                        "data:image/png;base64,{}",
                                        crate::assistant::encode_base64(png_bytes)
                                    ));
                                    let _ = GlobalUnlock(hmem);
                                }
                            }
                        }
                        // Release COM IStream
                        let vtbl = *(stream as *const *const usize);
                        let release: extern "system" fn(*mut std::ffi::c_void) -> u32 =
                            std::mem::transmute(*vtbl.add(2));
                        release(stream);
                    }
                    let _ = GdipDisposeImage(gp_bmp);
                }
                GdiplusShutdown(token);
            }
        }
        let _ = DeleteObject(hbm.into());
        out_url
    }
}

pub fn build_app_candidate(path: &Path, custom_name: Option<&str>) -> Option<ScannedAppCandidate> {
    if !path.is_file()
        || !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    {
        return None;
    }
    let clean_path = path
        .to_string_lossy()
        .strip_prefix(r"\\?\")
        .map(str::to_owned)
        .unwrap_or_else(|| path.to_string_lossy().into_owned());
    let name = custom_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(80).collect())
        .unwrap_or_else(|| candidate_display_name(path));
    let recommended = !is_ignored_app_entry(&name, path);
    let icon_data_url = extract_exe_icon_data_url(path);
    Some(ScannedAppCandidate {
        name,
        path: clean_path,
        icon_data_url,
        recommended,
    })
}

pub fn scan_app_candidates(folder: &Path) -> Result<Vec<ScannedAppCandidate>, String> {
    let root = folder
        .canonicalize()
        .map_err(|_| "Không mở được thư mục đã chọn.".to_owned())?;
    if !root.is_dir() {
        return Err("Đường dẫn đã chọn không phải là thư mục.".into());
    }

    let mut out = Vec::new();
    let mut seen_paths = std::collections::HashSet::new();
    let mut stack = vec![(root, 0usize)];
    const MAX_DEPTH: usize = 5;
    const MAX_RESULTS: usize = 500;

    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if out.len() >= MAX_RESULTS {
                break;
            }
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.is_dir() {
                if depth < MAX_DEPTH {
                    let skip = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|d| {
                            matches!(
                                d.to_lowercase().as_str(),
                                "node_modules"
                                    | ".git"
                                    | ".venv"
                                    | "venv"
                                    | "__pycache__"
                                    | "$recycle.bin"
                                    | "system volume information"
                                    | "windows"
                                    | "locales"
                            )
                        });
                    if !skip {
                        stack.push((path, depth + 1));
                    }
                }
                continue;
            }
            if !meta.is_file()
                || !path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
            {
                continue;
            }
            let raw_str = path.to_string_lossy().into_owned();
            let clean_str = raw_str.strip_prefix(r"\\?\").unwrap_or(&raw_str).to_owned();
            let key_path = clean_str.to_lowercase();
            if !seen_paths.insert(key_path) {
                continue;
            }
            if let Some(cand) = build_app_candidate(&path, None) {
                out.push(cand);
            }
        }
    }

    out.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.path.to_lowercase().cmp(&b.path.to_lowercase()))
    });
    Ok(out)
}

pub fn discover_app_candidates() -> Vec<ScannedAppCandidate> {
    discover_installed_apps()
        .into_iter()
        .filter_map(|(name, path)| build_app_candidate(Path::new(&path), Some(&name)))
        .collect()
}

fn processes() -> System {
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
    );
    system
}

fn volume(
    percent: Option<u8>,
    delta: Option<i16>,
    mute: Option<bool>,
    app: Option<String>,
) -> Result<Value, String> {
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(|e| e.to_string())?;
        let _apartment = Apartment;
        let compute_scalar = |current: f32| -> f32 {
            if let Some(p) = percent {
                f32::from(p) / 100.0
            } else if let Some(d) = delta {
                (current + (f32::from(d) / 100.0)).clamp(0.0, 1.0)
            } else {
                current
            }
        };
        let adjust = || -> windows::core::Result<Value> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            if let Some(app) = &app {
                let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
                let sessions = manager.GetSessionEnumerator()?;
                let processes = processes();
                let mut changed = 0;
                let mut final_pct = 0u8;
                let mut final_muted = false;
                for index in 0..sessions.GetCount()? {
                    let session = sessions.GetSession(index)?;
                    let control: IAudioSessionControl2 = session.cast()?;
                    let pid = sysinfo::Pid::from_u32(control.GetProcessId()?);
                    if processes
                        .process(pid)
                        .is_some_and(|p| p.name().to_string_lossy().eq_ignore_ascii_case(app))
                    {
                        let simple: ISimpleAudioVolume = session.cast()?;
                        let cur = simple.GetMasterVolume()?;
                        let next_scalar = compute_scalar(cur);
                        let target_mute = mute.unwrap_or(next_scalar <= 0.001);
                        simple.SetMute(target_mute, std::ptr::null())?;
                        if percent.is_some() || delta.is_some() {
                            simple.SetMasterVolume(next_scalar, std::ptr::null())?;
                        }
                        final_pct = (next_scalar * 100.0).round() as u8;
                        final_muted = target_mute;
                        changed += 1;
                    }
                }
                if changed == 0 {
                    return Ok(json!({"error": format!("Không có phiên âm thanh đang chạy của {app}.")}));
                }
                Ok(json!({"percent": final_pct, "muted": final_muted, "app": app, "sessions": changed}))
            } else {
                let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
                let cur = endpoint.GetMasterVolumeLevelScalar()?;
                let next_scalar = compute_scalar(cur);
                let target_mute = mute.unwrap_or(next_scalar <= 0.001);
                endpoint.SetMute(target_mute, std::ptr::null())?;
                if percent.is_some() || delta.is_some() {
                    endpoint.SetMasterVolumeLevelScalar(next_scalar, std::ptr::null())?;
                }
                let final_pct = (next_scalar * 100.0).round() as u8;
                Ok(json!({"percent": final_pct, "muted": target_mute, "scope": "system"}))
            }
        };
        adjust().map_err(|error| format!("Không chỉnh được âm lượng. {error}"))
    }
}

fn launch(app: String, path_str: &str) -> Result<Value, String> {
    #[link(name = "user32")]
    extern "system" {
        fn AttachThreadInput(id_attach: u32, id_attach_to: u32, f_attach: i32) -> i32;
    }

    let path = Path::new(path_str);
    let exists = path.is_file() || path.symlink_metadata().is_ok();
    if !path.is_absolute()
        || !exists
        || !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    {
        return Err("Đường dẫn ứng dụng phải là tệp .exe tuyệt đối.".into());
    }
    struct Search {
        pids: Vec<u32>,
        found: HWND,
    }
    unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> BOOL {
        let search = unsafe { &mut *(data.0 as *mut Search) };
        unsafe {
            if IsWindowVisible(hwnd).as_bool() && GetWindowTextLengthW(hwnd) > 0 {
                let mut pid = 0;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if search.pids.contains(&pid) {
                    search.found = hwnd;
                    return BOOL(0);
                }
            }
        }
        BOOL(1)
    }

    let wanted_canon = path.canonicalize().ok();
    let wanted_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_lowercase();
    let skip_window_reuse = matches!(
        wanted_name.as_str(),
        "explorer.exe" | "notepad.exe" | "calc.exe"
    );

    let pids: Vec<u32> = if skip_window_reuse {
        Vec::new()
    } else {
        processes()
            .processes()
            .iter()
            .filter_map(|(pid, process)| {
                if let (Some(exe), Some(wanted)) = (process.exe(), wanted_canon.as_ref()) {
                    if let Ok(running) = exe.canonicalize() {
                        if running
                            .to_string_lossy()
                            .eq_ignore_ascii_case(&wanted.to_string_lossy())
                        {
                            return Some(pid.as_u32());
                        }
                    }
                }
                (!wanted_name.is_empty()
                    && process
                        .name()
                        .to_string_lossy()
                        .eq_ignore_ascii_case(&wanted_name))
                .then(|| pid.as_u32())
            })
            .collect()
    };

    let mut search = Search {
        pids,
        found: HWND::default(),
    };
    if !search.pids.is_empty() {
        unsafe {
            let _ = EnumWindows(Some(collect), LPARAM((&mut search as *mut Search) as isize));
            if !search.found.0.is_null() {
                if IsIconic(search.found).as_bool() {
                    let _ = ShowWindow(search.found, SW_RESTORE);
                }
                let fg = GetForegroundWindow();
                let mut fg_tid = 0u32;
                if !fg.0.is_null() {
                    fg_tid = GetWindowThreadProcessId(fg, None);
                }
                let cur_tid = GetCurrentThreadId();
                if fg_tid != 0 && fg_tid != cur_tid {
                    let _ = AttachThreadInput(cur_tid, fg_tid, 1);
                    let _ = BringWindowToTop(search.found);
                    let _ = SetForegroundWindow(search.found);
                    let _ = AttachThreadInput(cur_tid, fg_tid, 0);
                } else {
                    let _ = SetForegroundWindow(search.found);
                }
                return Ok(json!({"app": app, "action": "focused"}));
            }
        }
    }

    let spawned = Command::new(path)
        .current_dir(path.parent().unwrap_or_else(|| Path::new(r"C:\")))
        .spawn();
    if spawned.is_err() {
        let target = HSTRING::from(path_str);
        let rc = unsafe {
            ShellExecuteW(
                None,
                &HSTRING::from("open"),
                &target,
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if rc.0 as isize <= 32 {
            return Err(format!("Windows không khởi chạy được {app}."));
        }
    }
    Ok(json!({"app": app, "action": "launched"}))
}

fn media_control(action: &str) -> Result<Value, String> {
    if action == "now_playing" {
        return query_now_playing();
    }
    let vk: u8 = match action {
        "play_pause" => 0xB3, // VK_MEDIA_PLAY_PAUSE
        "next" => 0xB0,       // VK_MEDIA_NEXT_TRACK
        "previous" => 0xB1,   // VK_MEDIA_PREV_TRACK
        "stop" => 0xB2,       // VK_MEDIA_STOP
        "mute" => 0xAD,       // VK_VOLUME_MUTE
        _ => return Err("Hành động media không hợp lệ.".into()),
    };
    unsafe {
        keybd_event(vk, 0, Default::default(), 0);
        keybd_event(vk, 0, KEYEVENTF_KEYUP, 0);
    }
    Ok(json!({"media_action": action, "status": "sent"}))
}

fn query_now_playing() -> Result<Value, String> {
    use windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;
    let procs = processes();
    let media_exes = [
        "spotify.exe",
        "vlc.exe",
        "music.ui.exe",
        "foobar2000.exe",
        "firefox.exe",
        "chrome.exe",
        "msedge.exe",
        "brave.exe",
    ];
    struct MediaWindows {
        items: Vec<(u32, String)>,
    }
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let out = unsafe { &mut *(lparam.0 as *mut MediaWindows) };
        unsafe {
            if IsWindowVisible(hwnd).as_bool() && GetWindowTextLengthW(hwnd) > 0 {
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                let mut buf = [0u16; 256];
                let len = GetWindowTextW(hwnd, &mut buf) as usize;
                if len > 0 {
                    out.items
                        .push((pid, String::from_utf16_lossy(&buf[..len])));
                }
            }
        }
        BOOL(1)
    }
    let mut collected = MediaWindows { items: Vec::new() };
    unsafe {
        let _ = EnumWindows(
            Some(enum_cb),
            LPARAM((&mut collected as *mut MediaWindows) as isize),
        );
    }
    let mut media_titles = Vec::new();
    for (pid, title) in collected.items {
        if let Some(p) = procs.process(sysinfo::Pid::from_u32(pid)) {
            let exe = p.name().to_string_lossy().to_lowercase();
            if media_exes.iter().any(|m| *m == exe) {
                if exe == "spotify.exe"
                    && (title.eq_ignore_ascii_case("Spotify Free")
                        || title.eq_ignore_ascii_case("Spotify Premium")
                        || title.eq_ignore_ascii_case("Spotify"))
                {
                    media_titles.push(json!({"app": exe, "status": "paused_or_idle"}));
                } else {
                    media_titles.push(json!({"app": exe, "title": title}));
                }
            }
        }
    }
    Ok(json!({"now_playing_candidates": media_titles}))
}

fn screenshot() -> Result<Value, String> {
    #[repr(C)]
    struct GdiplusStartupInput {
        gdiplus_version: u32,
        debug_event_callback: usize,
        suppress_background_thread: i32,
        suppress_external_codecs: i32,
    }
    #[link(name = "gdiplus")]
    extern "system" {
        fn GdiplusStartup(
            token: *mut usize,
            input: *const GdiplusStartupInput,
            output: *mut usize,
        ) -> i32;
        fn GdiplusShutdown(token: usize);
        fn GdipCreateBitmapFromHBITMAP(hbm: isize, hpal: isize, bitmap: *mut isize) -> i32;
        fn GdipSaveImageToFile(
            image: isize,
            filename: *const u16,
            clsid_encoder: *const GUID,
            encoder_params: usize,
        ) -> i32;
        fn GdipDisposeImage(image: isize) -> i32;
    }

    let user_profile = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .ok_or("Không xác định được thư mục người dùng.")?;
    let mut dir = user_profile.join("Pictures").join("Screenshots");
    if fs::create_dir_all(&dir).is_err() {
        dir = user_profile.join("Pictures");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let out_path = dir.join(format!("Jarvis_{stamp}.png"));

    unsafe {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let w = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1);
        let h = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1);

        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return Err("Không truy cập được màn hình để chụp ảnh.".into());
        }
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        let hbmp: HBITMAP = CreateCompatibleBitmap(screen_dc, w, h);
        let old = SelectObject(mem_dc, hbmp.into());
        let blt_ok = BitBlt(mem_dc, 0, 0, w, h, Some(screen_dc), x, y, SRCCOPY).is_ok();
        let _ = SelectObject(mem_dc, old);
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);
        if !blt_ok || hbmp.is_invalid() {
            if !hbmp.is_invalid() {
                let _ = DeleteObject(hbmp.into());
            }
            return Err("Chụp màn hình thất bại.".into());
        }

        let mut token = 0usize;
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: 0,
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        let mut saved_ok = false;
        if GdiplusStartup(&mut token, &input, std::ptr::null_mut()) == 0 {
            let mut gp_bmp = 0isize;
            if GdipCreateBitmapFromHBITMAP(hbmp.0 as isize, 0, &mut gp_bmp) == 0 && gp_bmp != 0 {
                // PNG Encoder CLSID: {557CF406-1A04-11D3-9A73-0000F81EF32E}
                let png_clsid = GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
                let mut wide: Vec<u16> = out_path.to_string_lossy().encode_utf16().collect();
                wide.push(0);
                saved_ok = GdipSaveImageToFile(gp_bmp, wide.as_ptr(), &png_clsid, 0) == 0;
                let _ = GdipDisposeImage(gp_bmp);
            }
            GdiplusShutdown(token);
        }
        let _ = DeleteObject(hbmp.into());
        if !saved_ok {
            return Err("Không lưu được tệp PNG ảnh chụp màn hình.".into());
        }
    }

    Ok(json!({
        "saved_path": out_path.to_string_lossy(),
        "action": "screenshot_saved"
    }))
}

fn hardware() -> Result<Value, String> {
    let mut system = System::new();
    system.refresh_cpu_usage();
    system.refresh_memory();
    thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    system.refresh_cpu_usage();
    let total = system.total_memory();
    let disks = Disks::new_with_refreshed_list();
    let all_disks: Vec<Value> = disks
        .list()
        .iter()
        .filter(|d| d.total_space() > 0)
        .map(|d| {
            json!({
                "mount": d.mount_point().to_string_lossy(),
                "free_bytes": d.available_space(),
                "total_bytes": d.total_space(),
                "used_percent": 100.0 * (d.total_space() - d.available_space()) as f64 / d.total_space() as f64
            })
        })
        .collect();
    let drive = std::env::var_os("SystemDrive").unwrap_or_else(|| "C:".into());
    let root = std::path::PathBuf::from(drive).join("\\");
    let disk = disks.list().iter().find(|disk| disk.mount_point() == root);
    Ok(json!({
        "cpu_percent": system.global_cpu_usage(),
        "memory_total_bytes": total,
        "memory_percent": (total > 0).then(|| 100.0 * system.used_memory() as f64 / total as f64),
        "disk_free_bytes": disk.as_ref().map(|d| d.available_space()),
        "disk_percent": disk.filter(|d| d.total_space() > 0)
            .map(|d| 100.0 * (d.total_space() - d.available_space()) as f64 / d.total_space() as f64),
        "disks": all_disks,
        "gpus": crate::assistant::query_gpus(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_folder_allowed_handles_verbatim_prefix_case_and_subfolders() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("sub_folder");
        fs::create_dir_all(&sub).unwrap();
        let outside = tempfile::tempdir().unwrap();

        let canon_root = dir.path().canonicalize().unwrap();
        let canon_sub = sub.canonicalize().unwrap();
        let canon_out = outside.path().canonicalize().unwrap();

        let allowed_raw = vec![dir.path().to_path_buf()];
        assert!(is_folder_allowed(&canon_root, &allowed_raw));
        assert!(is_folder_allowed(&canon_sub, &allowed_raw));
        assert!(!is_folder_allowed(&canon_out, &allowed_raw));

        let stripped = strip_verbatim_prefix(&canon_sub);
        assert!(!stripped.starts_with(r"\\?\"));
    }
}

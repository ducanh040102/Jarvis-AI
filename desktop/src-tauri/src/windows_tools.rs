use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{path::Path, process::Command, thread};
use sysinfo::{Disks, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use windows::{
    core::{Interface, BOOL, HSTRING, PCWSTR},
    Win32::{
        Foundation::{HWND, LPARAM},
        Media::Audio::{
            eMultimedia, eRender, Endpoints::IAudioEndpointVolume, IAudioSessionControl2,
            IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
        },
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
        },
        UI::{
            Shell::ShellExecuteW,
            WindowsAndMessaging::{
                EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowThreadProcessId,
                IsIconic, IsWindowVisible, SetForegroundWindow, ShowWindow, SW_RESTORE,
                SW_SHOWNORMAL,
            },
        },
    },
};

#[derive(Debug, Serialize, Deserialize)]
pub enum Operation {
    Volume { percent: u8, app: Option<String> },
    Launch { app: String, path: String },
    Hardware,
    Url { url: String },
}

pub fn execute(operation: Operation) -> Result<Value, String> {
    match operation {
        Operation::Volume { percent, app } => volume(percent, app),
        Operation::Hardware => hardware(),
        Operation::Launch { app, path } => launch(app, &path),
        Operation::Url { url } => {
            let target = HSTRING::from(&url);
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
                return Err("Windows không mở được URL.".into());
            }
            Ok(json!({"url": url, "action": "opened"}))
        }
    }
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

fn volume(percent: u8, app: Option<String>) -> Result<Value, String> {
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
        let adjust = || -> windows::core::Result<Value> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let scalar = f32::from(percent) / 100.0;
            if let Some(app) = &app {
                let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
                let sessions = manager.GetSessionEnumerator()?;
                let processes = processes();
                let mut changed = 0;
                for index in 0..sessions.GetCount()? {
                    let session = sessions.GetSession(index)?;
                    let control: IAudioSessionControl2 = session.cast()?;
                    let pid = sysinfo::Pid::from_u32(control.GetProcessId()?);
                    if processes
                        .process(pid)
                        .is_some_and(|p| p.name().to_string_lossy().eq_ignore_ascii_case(app))
                    {
                        session
                            .cast::<ISimpleAudioVolume>()?
                            .SetMasterVolume(scalar, std::ptr::null())?;
                        changed += 1;
                    }
                }
                if changed == 0 {
                    return Ok(json!({"error": format!("Không có phiên âm thanh của {app}.")}));
                }
                Ok(json!({"percent": percent, "app": app, "sessions": changed}))
            } else {
                let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
                endpoint.SetMasterVolumeLevelScalar(scalar, std::ptr::null())?;
                Ok(json!({"percent": percent}))
            }
        };
        adjust().map_err(|error| format!("Không chỉnh được âm lượng. {error}"))
    }
}

fn launch(app: String, path: &str) -> Result<Value, String> {
    let path = Path::new(path);
    if !path.is_absolute()
        || !path.is_file()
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
    let wanted = path.canonicalize().map_err(|e| e.to_string())?;
    let pids = processes()
        .processes()
        .iter()
        .filter_map(|(pid, process)| {
            let running = process.exe()?.canonicalize().ok()?;
            (running
                .to_string_lossy()
                .eq_ignore_ascii_case(&wanted.to_string_lossy()))
            .then(|| pid.as_u32())
        })
        .collect();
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
                let _ = SetForegroundWindow(search.found);
                if GetForegroundWindow() != search.found {
                    return Err("Windows không đưa được cửa sổ lên trước.".into());
                }
                return Ok(json!({"app": app, "action": "focused"}));
            }
        }
    }
    Command::new(path)
        .current_dir(path.parent().unwrap())
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(json!({"app": app, "action": "launched"}))
}

fn hardware() -> Result<Value, String> {
    let mut system = System::new();
    system.refresh_cpu_usage();
    system.refresh_memory();
    thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    system.refresh_cpu_usage();
    let total = system.total_memory();
    let drive = std::env::var_os("SystemDrive").unwrap_or_else(|| "C:".into());
    let root = std::path::PathBuf::from(drive).join("\\");
    let disks = Disks::new_with_refreshed_list();
    let disk = disks.list().iter().find(|disk| disk.mount_point() == root);
    Ok(json!({
        "cpu_percent": system.global_cpu_usage(),
        "memory_total_bytes": total,
        "memory_percent": (total > 0).then(|| 100.0 * system.used_memory() as f64 / total as f64),
        "disk_free_bytes": disk.as_ref().map(|d| d.available_space()),
        "disk_percent": disk.filter(|d| d.total_space() > 0)
            .map(|d| 100.0 * (d.total_space() - d.available_space()) as f64 / d.total_space() as f64),
    }))
}

use crate::chat::Outcome;
use serde_json::{json, Value};
use std::{mem::size_of, thread, time::Duration};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use windows::{
    core::{BSTR, BOOL},
    Win32::{
        Foundation::{HWND, LPARAM, RECT, WPARAM},
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
            },
            Threading::GetCurrentThreadId,
        },
        UI::{
            Accessibility::{
                CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern,
                IUIAutomationSelectionItemPattern, IUIAutomationTogglePattern,
                IUIAutomationTreeWalker, IUIAutomationValuePattern, UIA_ButtonControlTypeId,
                UIA_CheckBoxControlTypeId, UIA_ComboBoxControlTypeId, UIA_CustomControlTypeId,
                UIA_DataItemControlTypeId, UIA_DocumentControlTypeId, UIA_EditControlTypeId,
                UIA_GroupControlTypeId, UIA_HyperlinkControlTypeId, UIA_InvokePatternId,
                UIA_ListControlTypeId, UIA_ListItemControlTypeId, UIA_MenuBarControlTypeId,
                UIA_MenuControlTypeId, UIA_MenuItemControlTypeId, UIA_PaneControlTypeId,
                UIA_RadioButtonControlTypeId, UIA_SelectionItemPatternId, UIA_SliderControlTypeId,
                UIA_SplitButtonControlTypeId, UIA_TabControlTypeId, UIA_TabItemControlTypeId,
                UIA_TextControlTypeId, UIA_TogglePatternId, UIA_ToolBarControlTypeId,
                UIA_TreeItemControlTypeId, UIA_ValuePatternId, UIA_WindowControlTypeId,
                UIA_CONTROLTYPE_ID,
            },
            Input::KeyboardAndMouse::{
                SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT,
                KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MOUSEEVENTF_ABSOLUTE,
                MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN,
                MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL, MOUSEINPUT,
                VIRTUAL_KEY,
            },
            WindowsAndMessaging::{
                BringWindowToTop, EnumWindows, GetForegroundWindow, GetSystemMetrics,
                GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
                IsIconic, IsWindow, IsWindowVisible, PostMessageW, SetForegroundWindow,
                SetWindowPos, ShowWindow, SystemParametersInfoW, HWND_TOP, SM_CXVIRTUALSCREEN,
                SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SPI_GETWORKAREA,
                SWP_NOZORDER, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
                WM_CLOSE,
            },
        },
    },
};

#[link(name = "user32")]
extern "system" {
    fn AttachThreadInput(id_attach: u32, id_attach_to: u32, f_attach: i32) -> i32;
}

struct ComApartment(bool);
impl ComApartment {
    fn init() -> Outcome<Self> {
        unsafe {
            let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            if hr.is_ok() {
                Ok(Self(true))
            } else if hr.0 as u32 == 0x8001_0106 {
                // RPC_E_CHANGED_MODE: thread already has an apartment; do NOT call CoUninitialize
                Ok(Self(false))
            } else {
                Err(format!("Không khởi tạo được Windows COM: {hr:?}"))
            }
        }
    }
}
impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

#[derive(Clone)]
struct WindowEntry {
    hwnd: isize,
    pid: u32,
    process: String,
    title: String,
    minimized: bool,
    foreground: bool,
    rect: RECT,
}

fn enumerate_visible_windows() -> Vec<WindowEntry> {
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::Never),
    );

    let fg = unsafe { GetForegroundWindow() };
    struct RawWin {
        hwnd: HWND,
        pid: u32,
        title: String,
        minimized: bool,
        rect: RECT,
    }
    struct Collector {
        items: Vec<RawWin>,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let out = unsafe { &mut *(lparam.0 as *mut Collector) };
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return BOOL(1);
            }
            let mut buf = vec![0u16; (len as usize) + 2];
            let actual = GetWindowTextW(hwnd, &mut buf) as usize;
            if actual == 0 {
                return BOOL(1);
            }
            let title = String::from_utf16_lossy(&buf[..actual]).trim().to_owned();
            if title.is_empty() || title == "Program Manager" || title == "Jarvis Overlay" {
                return BOOL(1);
            }
            let mut rect = RECT::default();
            let _ = GetWindowRect(hwnd, &mut rect);
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            out.items.push(RawWin {
                hwnd,
                pid,
                title,
                minimized: IsIconic(hwnd).as_bool(),
                rect,
            });
        }
        BOOL(1)
    }

    let mut collector = Collector { items: Vec::new() };
    unsafe {
        let _ = EnumWindows(
            Some(enum_cb),
            LPARAM((&mut collector as *mut Collector) as isize),
        );
    }

    collector
        .items
        .into_iter()
        .map(|w| {
            let process = sys
                .process(sysinfo::Pid::from_u32(w.pid))
                .map(|p| p.name().to_string_lossy().into_owned())
                .unwrap_or_default();
            WindowEntry {
                hwnd: w.hwnd.0 as isize,
                pid: w.pid,
                process,
                title: w.title,
                minimized: w.minimized,
                foreground: w.hwnd == fg,
                rect: w.rect,
            }
        })
        .collect()
}

fn resolve_target_window(
    hwnd_opt: Option<isize>,
    title_or_proc: Option<&str>,
) -> Outcome<WindowEntry> {
    let windows = enumerate_visible_windows();
    if let Some(h) = hwnd_opt {
        if let Some(found) = windows.into_iter().find(|w| w.hwnd == h) {
            return Ok(found);
        }
        let raw_hwnd = HWND(h as *mut _);
        if unsafe { IsWindow(Some(raw_hwnd)).as_bool() } {
            let mut rect = RECT::default();
            unsafe {
                let _ = GetWindowRect(raw_hwnd, &mut rect);
            }
            return Ok(WindowEntry {
                hwnd: h,
                pid: 0,
                process: String::new(),
                title: format!("HWND {h}"),
                minimized: unsafe { IsIconic(raw_hwnd).as_bool() },
                foreground: unsafe { GetForegroundWindow() == raw_hwnd },
                rect,
            });
        }
        return Err(format!("Không tìm thấy cửa sổ với mã hwnd={h}."));
    }

    if let Some(query) = title_or_proc.map(str::trim).filter(|s| !s.is_empty()) {
        let q = query.to_lowercase();
        if let Some(found) = windows
            .iter()
            .find(|w| w.title.to_lowercase() == q || w.process.to_lowercase() == q)
            .or_else(|| {
                windows.iter().find(|w| {
                    w.title.to_lowercase().contains(&q) || w.process.to_lowercase().contains(&q)
                })
            })
        {
            return Ok(found.clone());
        }
        return Err(format!(
            "Không tìm thấy cửa sổ nào khớp với '{query}'. Hãy gọi manage_windows(action='list') để xem danh sách."
        ));
    }

    windows
        .into_iter()
        .find(|w| w.foreground)
        .ok_or_else(|| "Không xác định được cửa sổ đang mở ở tiền cảnh.".into())
}

fn focus_hwnd(hwnd: HWND) {
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let fg = GetForegroundWindow();
        let fg_tid = if !fg.0.is_null() {
            GetWindowThreadProcessId(fg, None)
        } else {
            0
        };
        let cur_tid = GetCurrentThreadId();
        if fg_tid != 0 && fg_tid != cur_tid {
            let _ = AttachThreadInput(cur_tid, fg_tid, 1);
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
            let _ = AttachThreadInput(cur_tid, fg_tid, 0);
        } else {
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

// ── Tier 1A: manage_windows ──────────────────────────────────────────────────

pub fn manage_windows(
    action: &str,
    hwnd: Option<isize>,
    target: Option<&str>,
) -> Outcome<Value> {
    let act = action.trim().to_ascii_lowercase();
    if act == "list" {
        let list: Vec<Value> = enumerate_visible_windows()
            .into_iter()
            .take(80)
            .map(|w| {
                json!({
                    "hwnd": w.hwnd,
                    "title": w.title,
                    "process": w.process,
                    "pid": w.pid,
                    "foreground": w.foreground,
                    "minimized": w.minimized,
                    "rect": {
                        "x": w.rect.left,
                        "y": w.rect.top,
                        "width": (w.rect.right - w.rect.left).max(0),
                        "height": (w.rect.bottom - w.rect.top).max(0),
                    }
                })
            })
            .collect();
        return Ok(json!({"count": list.len(), "windows": list}));
    }

    if hwnd.is_none() && target.map(str::trim).unwrap_or("").is_empty() && act == "close" {
        return Err("Khi đóng cửa sổ (close), cần chỉ định rõ hwnd hoặc title/process.".into());
    }

    let win = resolve_target_window(hwnd, target)?;
    let raw_hwnd = HWND(win.hwnd as *mut _);

    unsafe {
        match act.as_str() {
            "focus" => {
                focus_hwnd(raw_hwnd);
            }
            "minimize" => {
                let _ = ShowWindow(raw_hwnd, SW_MINIMIZE);
            }
            "maximize" => {
                let _ = ShowWindow(raw_hwnd, SW_MAXIMIZE);
                focus_hwnd(raw_hwnd);
            }
            "restore" => {
                let _ = ShowWindow(raw_hwnd, SW_RESTORE);
                focus_hwnd(raw_hwnd);
            }
            "close" => {
                let lower_proc = win.process.to_ascii_lowercase();
                if lower_proc == "jarvis-desktop.exe" {
                    return Err("Không tự đóng cửa sổ chính của Jarvis qua công cụ này.".into());
                }
                let _ = PostMessageW(Some(raw_hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            "snap_left" | "snap_right" => {
                let mut work = RECT::default();
                SystemParametersInfoW(
                    SPI_GETWORKAREA,
                    0,
                    Some((&mut work as *mut RECT) as *mut _),
                    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
                )
                .map_err(|_| "Không đọc được vùng làm việc màn hình.".to_owned())?;
                let total_w = (work.right - work.left).max(400);
                let total_h = (work.bottom - work.top).max(300);
                let half_w = total_w / 2;
                let x = if act == "snap_left" {
                    work.left
                } else {
                    work.left + half_w
                };
                let _ = ShowWindow(raw_hwnd, SW_RESTORE);
                SetWindowPos(
                    raw_hwnd,
                    Some(HWND_TOP),
                    x,
                    work.top,
                    half_w,
                    total_h,
                    SWP_NOZORDER,
                )
                .map_err(|_| "Không đặt lại được vị trí cửa sổ.".to_owned())?;
                focus_hwnd(raw_hwnd);
            }
            _ => {
                return Err(format!(
                    "Hành động cửa sổ '{action}' không hợp lệ (hỗ trợ: list, focus, minimize, maximize, restore, close, snap_left, snap_right)."
                ));
            }
        }
    }

    Ok(json!({
        "action": act,
        "hwnd": win.hwnd,
        "title": win.title,
        "process": win.process,
        "status": "ok",
    }))
}

// ── Tier 1B: send_input (Unicode Text, Key Combos, Mouse Coordinates) ────────

pub fn parse_key_combo(spec: &str) -> Outcome<Vec<u16>> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err("Tổ hợp phím (keys) không được để trống.".into());
    }
    let mut vks = Vec::new();
    for part in trimmed.split('+').map(str::trim).filter(|s| !s.is_empty()) {
        let vk = map_key_token(part)?;
        if !vks.contains(&vk) {
            vks.push(vk);
        }
    }
    if vks.is_empty() {
        return Err("Không nhận diện được phím hợp lệ.".into());
    }
    // Block Ctrl+Alt+Delete
    if vks.contains(&0x11) && vks.contains(&0x12) && vks.contains(&0x2E) {
        return Err("Không cho phép gửi tổ hợp phím hệ thống Ctrl+Alt+Delete.".into());
    }
    Ok(vks)
}

fn map_key_token(token: &str) -> Outcome<u16> {
    let upper = token.to_ascii_uppercase();
    if upper.len() == 1 {
        let b = upper.as_bytes()[0];
        if b.is_ascii_uppercase() || b.is_ascii_digit() {
            return Ok(u16::from(b));
        }
    }
    match upper.as_str() {
        "CTRL" | "CONTROL" => Ok(0x11),
        "SHIFT" => Ok(0x10),
        "ALT" | "MENU" => Ok(0x12),
        "WIN" | "LWIN" | "SUPER" | "META" => Ok(0x5B),
        "ENTER" | "RETURN" => Ok(0x0D),
        "TAB" => Ok(0x09),
        "SPACE" | "SPACEBAR" => Ok(0x20),
        "ESC" | "ESCAPE" => Ok(0x1B),
        "BACKSPACE" | "BKSP" => Ok(0x08),
        "DELETE" | "DEL" => Ok(0x2E),
        "INSERT" | "INS" => Ok(0x2D),
        "HOME" => Ok(0x24),
        "END" => Ok(0x23),
        "PAGEUP" | "PGUP" => Ok(0x21),
        "PAGEDOWN" | "PGDN" => Ok(0x22),
        "LEFT" | "ARROWLEFT" => Ok(0x25),
        "UP" | "ARROWUP" => Ok(0x26),
        "RIGHT" | "ARROWRIGHT" => Ok(0x27),
        "DOWN" | "ARROWDOWN" => Ok(0x28),
        "PLUS" | "=" => Ok(0xBB),
        "MINUS" | "-" => Ok(0xBD),
        "COMMA" | "," => Ok(0xBC),
        "PERIOD" | "." => Ok(0xBE),
        "SLASH" | "/" => Ok(0xBF),
        "BACKQUOTE" | "`" => Ok(0xC0),
        "F1" => Ok(0x70),
        "F2" => Ok(0x71),
        "F3" => Ok(0x72),
        "F4" => Ok(0x73),
        "F5" => Ok(0x74),
        "F6" => Ok(0x75),
        "F7" => Ok(0x76),
        "F8" => Ok(0x77),
        "F9" => Ok(0x78),
        "F10" => Ok(0x79),
        "F11" => Ok(0x7A),
        "F12" => Ok(0x7B),
        _ => Err(format!("Phím '{token}' không hợp lệ hoặc chưa được hỗ trợ.")),
    }
}

fn send_unicode_string(text: &str) -> Outcome<usize> {
    if text.chars().count() > 8_000 {
        return Err("Văn bản gõ tự động tối đa 8.000 ký tự mỗi lần.".into());
    }
    let mut inputs: Vec<INPUT> = Vec::with_capacity(text.len() * 2);
    for ch in text.chars() {
        if ch == '\r' {
            continue;
        }
        if ch == '\n' {
            inputs.push(vk_input(0x0D, false));
            inputs.push(vk_input(0x0D, true));
            continue;
        }
        let mut utf16 = [0u16; 2];
        for &unit in ch.encode_utf16(&mut utf16).iter() {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(0),
                        wScan: unit,
                        dwFlags: KEYEVENTF_UNICODE,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(0),
                        wScan: unit,
                        dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
        }
    }
    if inputs.is_empty() {
        return Ok(0);
    }
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent == 0 {
        return Err("Windows chặn thao tác gõ phím (có thể cửa sổ đích đang chạy quyền Administrator).".into());
    }
    Ok(text.chars().count())
}

fn vk_input(vk: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: 0,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    KEYBD_EVENT_FLAGS(0)
                },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send_vk_chord(vks: &[u16]) -> Outcome<()> {
    let mut inputs = Vec::with_capacity(vks.len() * 2);
    for &vk in vks {
        inputs.push(vk_input(vk, false));
    }
    for &vk in vks.iter().rev() {
        inputs.push(vk_input(vk, true));
    }
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent == 0 {
        return Err("Windows chặn thao tác gửi phím tắt.".into());
    }
    Ok(())
}

fn normalize_screen_coords(x: i32, y: i32) -> (i32, i32) {
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1);
        let nx = (((x - vx) as i64 * 65535) / (vw - 1).max(1) as i64).clamp(0, 65535) as i32;
        let ny = (((y - vy) as i64 * 65535) / (vh - 1).max(1) as i64).clamp(0, 65535) as i32;
        (nx, ny)
    }
}

fn click_screen_point(x: i32, y: i32, right: bool, double: bool) -> Outcome<()> {
    let (nx, ny) = normalize_screen_coords(x, y);
    let base_flags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
    let (down_flag, up_flag) = if right {
        (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)
    } else {
        (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
    };

    let make_mouse = |flags| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: nx,
                dy: ny,
                mouseData: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };

    let mut seq = vec![
        make_mouse(base_flags),
        make_mouse(base_flags | down_flag),
        make_mouse(base_flags | up_flag),
    ];
    if double {
        seq.push(make_mouse(base_flags | down_flag));
        seq.push(make_mouse(base_flags | up_flag));
    }
    let sent = unsafe { SendInput(&seq, size_of::<INPUT>() as i32) };
    if sent == 0 {
        return Err("Windows chặn thao tác click chuột.".into());
    }
    Ok(())
}

pub fn send_input(
    action: &str,
    text: Option<&str>,
    keys: Option<&str>,
    x: Option<i32>,
    y: Option<i32>,
    scroll_delta: Option<i32>,
) -> Outcome<Value> {
    let act = action.trim().to_ascii_lowercase();
    match act.as_str() {
        "type_text" => {
            let content = text.ok_or("Thiếu tham số text cần gõ.")?;
            let chars = send_unicode_string(content)?;
            Ok(json!({"action": "type_text", "chars": chars, "status": "ok"}))
        }
        "key_combo" | "keys" => {
            let spec = keys.or(text).ok_or("Thiếu tham số keys (ví dụ: 'Ctrl+S', 'Enter').")?;
            let vks = parse_key_combo(spec)?;
            send_vk_chord(&vks)?;
            Ok(json!({"action": "key_combo", "keys": spec, "status": "ok"}))
        }
        "click" | "double_click" | "right_click" => {
            let px = x.ok_or("Thiếu tọa độ x trên màn hình.")?;
            let py = y.ok_or("Thiếu tọa độ y trên màn hình.")?;
            click_screen_point(px, py, act == "right_click", act == "double_click")?;
            Ok(json!({"action": act, "x": px, "y": py, "status": "ok"}))
        }
        "move" => {
            let px = x.ok_or("Thiếu tọa độ x.")?;
            let py = y.ok_or("Thiếu tọa độ y.")?;
            let (nx, ny) = normalize_screen_coords(px, py);
            let inp = [INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: nx,
                        dy: ny,
                        mouseData: 0,
                        dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            }];
            unsafe {
                SendInput(&inp, size_of::<INPUT>() as i32);
            }
            Ok(json!({"action": "move", "x": px, "y": py, "status": "ok"}))
        }
        "scroll" => {
            let delta = scroll_delta.unwrap_or(-360).clamp(-4800, 4800);
            if let (Some(px), Some(py)) = (x, y) {
                let (nx, ny) = normalize_screen_coords(px, py);
                let move_inp = [INPUT {
                    r#type: INPUT_MOUSE,
                    Anonymous: INPUT_0 {
                        mi: MOUSEINPUT {
                            dx: nx,
                            dy: ny,
                            mouseData: 0,
                            dwFlags: MOUSEEVENTF_MOVE
                                | MOUSEEVENTF_ABSOLUTE
                                | MOUSEEVENTF_VIRTUALDESK,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                }];
                unsafe {
                    SendInput(&move_inp, size_of::<INPUT>() as i32);
                }
            }
            let wheel_inp = [INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: delta as u32,
                        dwFlags: MOUSEEVENTF_WHEEL,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            }];
            unsafe {
                SendInput(&wheel_inp, size_of::<INPUT>() as i32);
            }
            Ok(json!({"action": "scroll", "delta": delta, "status": "ok"}))
        }
        _ => Err(format!(
            "Hành động send_input '{action}' không hợp lệ (hỗ trợ: type_text, key_combo, click, double_click, right_click, move, scroll)."
        )),
    }
}

// ── Tier 2: Windows UI Automation (ui_inspect & ui_action) ───────────────────

#[allow(non_upper_case_globals)]
fn control_type_label(ct: UIA_CONTROLTYPE_ID) -> Option<&'static str> {
    match ct {
        UIA_ButtonControlTypeId | UIA_SplitButtonControlTypeId => Some("Button"),
        UIA_EditControlTypeId => Some("Edit"),
        UIA_DocumentControlTypeId => Some("Document"),
        UIA_ComboBoxControlTypeId => Some("ComboBox"),
        UIA_CheckBoxControlTypeId => Some("CheckBox"),
        UIA_RadioButtonControlTypeId => Some("RadioButton"),
        UIA_MenuItemControlTypeId => Some("MenuItem"),
        UIA_MenuBarControlTypeId | UIA_MenuControlTypeId => Some("Menu"),
        UIA_TabItemControlTypeId => Some("TabItem"),
        UIA_TabControlTypeId => Some("Tab"),
        UIA_ListItemControlTypeId | UIA_DataItemControlTypeId => Some("ListItem"),
        UIA_ListControlTypeId => Some("List"),
        UIA_HyperlinkControlTypeId => Some("Hyperlink"),
        UIA_TreeItemControlTypeId => Some("TreeItem"),
        UIA_SliderControlTypeId => Some("Slider"),
        UIA_ToolBarControlTypeId => Some("ToolBar"),
        UIA_TextControlTypeId => Some("Text"),
        UIA_WindowControlTypeId => Some("Window"),
        UIA_PaneControlTypeId | UIA_GroupControlTypeId | UIA_CustomControlTypeId => None,
        _ => None,
    }
}

struct UiNodeSnapshot {
    index: usize,
    element: IUIAutomationElement,
    automation_id: String,
    control_type: &'static str,
    name: String,
    value: String,
    enabled: bool,
    rect: RECT,
}

unsafe fn collect_ui_tree(
    uia: &IUIAutomation,
    root_el: &IUIAutomationElement,
    filter_opt: Option<&str>,
    max_elements: usize,
) -> Outcome<Vec<UiNodeSnapshot>> {
    let walker: IUIAutomationTreeWalker = uia
        .ControlViewWalker()
        .map_err(|e| format!("Không tạo được ControlViewWalker: {e}"))?;
    let filter_lower = filter_opt
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);

    let mut collected = Vec::new();
    let mut visited = 0usize;
    const MAX_VISITED: usize = 900;
    const MAX_DEPTH: usize = 12;

    unsafe fn dfs(
        walker: &IUIAutomationTreeWalker,
        node: &IUIAutomationElement,
        depth: usize,
        visited: &mut usize,
        max_elements: usize,
        filter_lower: Option<&str>,
        out: &mut Vec<UiNodeSnapshot>,
    ) {
        if *visited >= MAX_VISITED || out.len() >= max_elements || depth > MAX_DEPTH {
            return;
        }
        *visited += 1;

        if depth > 0 {
            let offscreen = node
                .CurrentIsOffscreen()
                .map(|b| b.as_bool())
                .unwrap_or(false);
            if !offscreen {
                if let Ok(ct) = node.CurrentControlType() {
                    if let Some(ct_name) = control_type_label(ct) {
                        let name = node
                            .CurrentName()
                            .map(|b| b.to_string())
                            .unwrap_or_default()
                            .trim()
                            .to_owned();
                        let auto_id = node
                            .CurrentAutomationId()
                            .map(|b| b.to_string())
                            .unwrap_or_default()
                            .trim()
                            .to_owned();
                        let rect = node.CurrentBoundingRectangle().unwrap_or_default();
                        let w = rect.right - rect.left;
                        let h = rect.bottom - rect.top;

                        // Include interactive controls or labelled Text
                        let meaningful = w > 0
                            && h > 0
                            && (ct_name != "Text" || !name.is_empty())
                            && (!name.is_empty()
                                || !auto_id.is_empty()
                                || matches!(
                                    ct_name,
                                    "Edit" | "Document" | "ComboBox" | "Button" | "CheckBox"
                                ));

                        if meaningful {
                            let value = node
                                .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                                .ok()
                                .and_then(|vp| vp.CurrentValue().ok())
                                .map(|b| b.to_string())
                                .unwrap_or_default()
                                .chars()
                                .take(200)
                                .collect::<String>();

                            let pass_filter = match filter_lower {
                                Some(f) => {
                                    name.to_lowercase().contains(f)
                                        || auto_id.to_lowercase().contains(f)
                                        || ct_name.to_lowercase().contains(f)
                                        || value.to_lowercase().contains(f)
                                }
                                None => true,
                            };

                            if pass_filter {
                                let enabled = node
                                    .CurrentIsEnabled()
                                    .map(|b| b.as_bool())
                                    .unwrap_or(true);
                                let idx = out.len() + 1;
                                out.push(UiNodeSnapshot {
                                    index: idx,
                                    element: node.clone(),
                                    automation_id: auto_id,
                                    control_type: ct_name,
                                    name: name.chars().take(160).collect(),
                                    value,
                                    enabled,
                                    rect,
                                });
                            }
                        }
                    }
                }
            }
        }

        if depth < MAX_DEPTH && *visited < MAX_VISITED && out.len() < max_elements {
            let mut child_opt = walker.GetFirstChildElement(node).ok();
            while let Some(child) = child_opt {
                dfs(
                    walker,
                    &child,
                    depth + 1,
                    visited,
                    max_elements,
                    filter_lower,
                    out,
                );
                if *visited >= MAX_VISITED || out.len() >= max_elements {
                    break;
                }
                child_opt = walker.GetNextSiblingElement(&child).ok();
            }
        }
    }

    dfs(
        &walker,
        root_el,
        0,
        &mut visited,
        max_elements,
        filter_lower.as_deref(),
        &mut collected,
    );
    Ok(collected)
}

pub fn ui_inspect(
    hwnd: Option<isize>,
    window_title: Option<&str>,
    filter: Option<&str>,
    max_elements: Option<usize>,
) -> Outcome<Value> {
    let _com = ComApartment::init()?;
    let win = resolve_target_window(hwnd, window_title)?;
    let raw_hwnd = HWND(win.hwnd as *mut _);
    let cap = max_elements.unwrap_or(80).clamp(1, 150);

    unsafe {
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL)
            .map_err(|e| format!("Không khởi tạo được IUIAutomation: {e}"))?;
        let root_el = uia
            .ElementFromHandle(raw_hwnd)
            .map_err(|e| format!("Không đọc được cây giao diện của cửa sổ '{}': {e}", win.title))?;
        let nodes = collect_ui_tree(&uia, &root_el, filter, cap)?;

        let elements: Vec<Value> = nodes
            .into_iter()
            .map(|n| {
                let w = (n.rect.right - n.rect.left).max(0);
                let h = (n.rect.bottom - n.rect.top).max(0);
                let mut obj = json!({
                    "index": n.index,
                    "control_type": n.control_type,
                    "name": n.name,
                    "enabled": n.enabled,
                    "rect": {
                        "x": n.rect.left,
                        "y": n.rect.top,
                        "width": w,
                        "height": h,
                        "center_x": n.rect.left + w / 2,
                        "center_y": n.rect.top + h / 2,
                    }
                });
                if !n.automation_id.is_empty() {
                    obj["automation_id"] = json!(n.automation_id);
                }
                if !n.value.is_empty() {
                    obj["value"] = json!(n.value);
                }
                obj
            })
            .collect();

        Ok(json!({
            "window": {
                "hwnd": win.hwnd,
                "title": win.title,
                "process": win.process,
            },
            "element_count": elements.len(),
            "hint": if elements.is_empty() {
                "Cửa sổ này không lộ cây UI Automation (ví dụ game/canvas). Hãy kết hợp inspect_active_window (Vision) và send_input."
            } else {
                "Dùng ui_action với index, automation_id hoặc name để tương tác chính xác."
            },
            "elements": elements,
        }))
    }
}

#[allow(clippy::too_many_arguments)]
pub fn ui_action(
    action: &str,
    hwnd: Option<isize>,
    window_title: Option<&str>,
    index: Option<usize>,
    automation_id: Option<&str>,
    name: Option<&str>,
    control_type: Option<&str>,
    value: Option<&str>,
) -> Outcome<Value> {
    let act = action.trim().to_ascii_lowercase();
    if !matches!(
        act.as_str(),
        "invoke" | "set_value" | "focus" | "click_center" | "toggle" | "select"
    ) {
        return Err(format!(
            "Hành động ui_action '{action}' không hợp lệ (hỗ trợ: invoke, set_value, focus, click_center, toggle, select)."
        ));
    }
    if index.is_none()
        && automation_id.map(str::trim).unwrap_or("").is_empty()
        && name.map(str::trim).unwrap_or("").is_empty()
    {
        return Err("Cần truyền ít nhất một trong các bộ chọn: index, automation_id hoặc name.".into());
    }

    let _com = ComApartment::init()?;
    let win = resolve_target_window(hwnd, window_title)?;
    let raw_hwnd = HWND(win.hwnd as *mut _);

    unsafe {
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL)
            .map_err(|e| format!("Không khởi tạo được IUIAutomation: {e}"))?;
        let root_el = uia
            .ElementFromHandle(raw_hwnd)
            .map_err(|e| format!("Không đọc được cửa sổ '{}': {e}", win.title))?;
        let nodes = collect_ui_tree(&uia, &root_el, None, 150)?;

        let ct_want = control_type
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_lowercase);
        let id_want = automation_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);
        let name_want = name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);

        let matched = if let Some(idx) = index {
            nodes.into_iter().find(|n| n.index == idx)
        } else {
            // Try exact name/id match first, then substring match
            nodes
                .iter()
                .position(|n| {
                    let ct_ok = ct_want
                        .as_ref()
                        .is_none_or(|c| n.control_type.to_ascii_lowercase() == *c);
                    let id_ok = id_want
                        .as_ref()
                        .is_none_or(|id| n.automation_id.to_lowercase() == *id);
                    let nm_ok = name_want
                        .as_ref()
                        .is_none_or(|nm| n.name.to_lowercase() == *nm);
                    ct_ok && id_ok && nm_ok
                })
                .or_else(|| {
                    nodes.iter().position(|n| {
                        let ct_ok = ct_want
                            .as_ref()
                            .is_none_or(|c| n.control_type.to_ascii_lowercase() == *c);
                        let id_ok = id_want
                            .as_ref()
                            .is_none_or(|id| n.automation_id.to_lowercase().contains(id));
                        let nm_ok = name_want
                            .as_ref()
                            .is_none_or(|nm| n.name.to_lowercase().contains(nm));
                        ct_ok && id_ok && nm_ok
                    })
                })
                .and_then(|pos| nodes.into_iter().nth(pos))
        }
        .ok_or_else(|| {
            "Không tìm thấy phần tử UI khớp bộ chọn. Hãy chạy lại ui_inspect để lấy danh sách mới nhất."
                .to_owned()
        })?;

        let cx = matched.rect.left + (matched.rect.right - matched.rect.left) / 2;
        let cy = matched.rect.top + (matched.rect.bottom - matched.rect.top) / 2;
        let mut method_used = act.as_str();

        match act.as_str() {
            "focus" => {
                focus_hwnd(raw_hwnd);
                let _ = matched.element.SetFocus();
            }
            "click_center" => {
                focus_hwnd(raw_hwnd);
                thread::sleep(Duration::from_millis(40));
                click_screen_point(cx, cy, false, false)?;
            }
            "invoke" => {
                if let Ok(pat) = matched
                    .element
                    .GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
                {
                    pat.Invoke()
                        .map_err(|e| format!("Không bấm được nút '{}': {e}", matched.name))?;
                } else {
                    method_used = "click_center_fallback";
                    focus_hwnd(raw_hwnd);
                    thread::sleep(Duration::from_millis(40));
                    click_screen_point(cx, cy, false, false)?;
                }
            }
            "toggle" => {
                if let Ok(pat) = matched
                    .element
                    .GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
                {
                    pat.Toggle()
                        .map_err(|e| format!("Không bật/tắt được '{}': {e}", matched.name))?;
                } else {
                    method_used = "click_center_fallback";
                    focus_hwnd(raw_hwnd);
                    thread::sleep(Duration::from_millis(40));
                    click_screen_point(cx, cy, false, false)?;
                }
            }
            "select" => {
                if let Ok(pat) = matched
                    .element
                    .GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(
                        UIA_SelectionItemPatternId,
                    )
                {
                    pat.Select()
                        .map_err(|e| format!("Không chọn được '{}': {e}", matched.name))?;
                } else {
                    method_used = "click_center_fallback";
                    focus_hwnd(raw_hwnd);
                    thread::sleep(Duration::from_millis(40));
                    click_screen_point(cx, cy, false, false)?;
                }
            }
            "set_value" => {
                let val_str = value.ok_or("Thiếu tham số value khi gọi ui_action(set_value).")?;
                if let Ok(pat) = matched
                    .element
                    .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                {
                    let bstr = BSTR::from(val_str);
                    if pat.SetValue(&bstr).is_err() {
                        method_used = "send_input_fallback";
                        focus_hwnd(raw_hwnd);
                        let _ = matched.element.SetFocus();
                        click_screen_point(cx, cy, false, false)?;
                        thread::sleep(Duration::from_millis(35));
                        let _ = send_vk_chord(&[0x11, u16::from(b'A')]);
                        thread::sleep(Duration::from_millis(20));
                        send_unicode_string(val_str)?;
                    }
                } else {
                    method_used = "send_input_fallback";
                    focus_hwnd(raw_hwnd);
                    let _ = matched.element.SetFocus();
                    click_screen_point(cx, cy, false, false)?;
                    thread::sleep(Duration::from_millis(35));
                    let _ = send_vk_chord(&[0x11, u16::from(b'A')]);
                    thread::sleep(Duration::from_millis(20));
                    send_unicode_string(val_str)?;
                }
            }
            _ => unreachable!(),
        }

        Ok(json!({
            "action": act,
            "method": method_used,
            "window": win.title,
            "element": {
                "index": matched.index,
                "control_type": matched.control_type,
                "name": matched.name,
                "automation_id": matched.automation_id,
                "center_x": cx,
                "center_y": cy,
            },
            "status": "ok",
        }))
    }
}

use crate::{chat::Outcome, voice::VoiceSettings};
use serde::Serialize;
use std::{
    sync::{mpsc, Mutex},
    thread,
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::{HWND, LPARAM, RECT, WPARAM},
        Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
        },
        System::Threading::GetCurrentThreadId,
        UI::{
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT,
                MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
            },
            WindowsAndMessaging::{
                GetWindowLongPtrW, PeekMessageW, PostThreadMessageW, SetWindowLongPtrW,
                SetWindowPos, ShowWindow, SystemParametersInfoW, GWL_EXSTYLE, HWND_TOPMOST, MSG,
                PM_REMOVE, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOSIZE, SW_HIDE,
                SW_SHOWNOACTIVATE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WM_HOTKEY, WM_QUIT,
                WM_USER, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
                WS_EX_TRANSPARENT,
            },
        },
    },
};

const WM_APPLY_HOTKEYS: u32 = WM_USER + 41;
const ID_OPEN: i32 = 101;
const ID_PTT: i32 = 102;
const ID_STOP: i32 = 103;

#[derive(Clone, Debug)]
pub enum HotkeyEvent {
    OpenWindow,
    PttPressed,
    PttReleased,
    StopAudio,
}

#[derive(Clone, Serialize)]
pub struct OverlayPayload {
    pub phase: String,
    pub detail: String,
}

pub fn parse_hotkey(input: &str) -> Outcome<(HOT_KEY_MODIFIERS, u32, String)> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Tổ hợp phím trống.".into());
    }
    let mut mods = HOT_KEY_MODIFIERS(0);
    let mut mod_names = Vec::new();
    let mut key_code: Option<(u32, String)> = None;

    for raw_part in trimmed.split('+').map(str::trim).filter(|s| !s.is_empty()) {
        let upper = raw_part.to_ascii_uppercase();
        match upper.as_str() {
            "CTRL" | "CONTROL" => {
                mods |= MOD_CONTROL;
                if !mod_names.contains(&"Ctrl") {
                    mod_names.push("Ctrl");
                }
            }
            "SHIFT" => {
                mods |= MOD_SHIFT;
                if !mod_names.contains(&"Shift") {
                    mod_names.push("Shift");
                }
            }
            "ALT" => {
                mods |= MOD_ALT;
                if !mod_names.contains(&"Alt") {
                    mod_names.push("Alt");
                }
            }
            "WIN" | "SUPER" | "META" => {
                mods |= MOD_WIN;
                if !mod_names.contains(&"Win") {
                    mod_names.push("Win");
                }
            }
            _ => {
                if key_code.is_some() {
                    return Err("Chỉ chọn một phím chính kèm Ctrl/Alt/Shift.".into());
                }
                key_code = Some(parse_virtual_key(&upper)?);
            }
        }
    }

    let (vk, key_label) = key_code.ok_or("Cần ít nhất một phím chính (ví dụ Space, J, F8).")?;
    let is_fn_key = (0x70..=0x7B).contains(&vk);
    if mods.0 == 0 && !is_fn_key {
        return Err("Phím thường cần kết hợp với Ctrl, Alt hoặc Shift để không chặn gõ chữ.".into());
    }
    let mut canonical = mod_names
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    canonical.push(key_label);
    Ok((mods | MOD_NOREPEAT, vk, canonical.join("+")))
}

fn parse_virtual_key(upper: &str) -> Outcome<(u32, String)> {
    if upper.len() == 1 {
        let b = upper.as_bytes()[0];
        if b.is_ascii_uppercase() || b.is_ascii_digit() {
            return Ok((u32::from(b), upper.to_owned()));
        }
    }
    match upper {
        "SPACE" | "SPACEBAR" => Ok((0x20, "Space".into())),
        "TAB" => Ok((0x09, "Tab".into())),
        "ESC" | "ESCAPE" => Ok((0x1B, "Esc".into())),
        "BACKQUOTE" | "GRAVE" | "`" | "~" => Ok((0xC0, "`".into())),
        "F1" => Ok((0x70, "F1".into())),
        "F2" => Ok((0x71, "F2".into())),
        "F3" => Ok((0x72, "F3".into())),
        "F4" => Ok((0x73, "F4".into())),
        "F5" => Ok((0x74, "F5".into())),
        "F6" => Ok((0x75, "F6".into())),
        "F7" => Ok((0x76, "F7".into())),
        "F8" => Ok((0x77, "F8".into())),
        "F9" => Ok((0x78, "F9".into())),
        "F10" => Ok((0x79, "F10".into())),
        "F11" => Ok((0x7A, "F11".into())),
        "F12" => Ok((0x7B, "F12".into())),
        _ => Err(format!("Chưa hỗ trợ phím '{upper}'. Hãy dùng A–Z, 0–9, Space, `, Esc hoặc F1–F12.")),
    }
}

struct ApplyRequest {
    open: String,
    ptt: String,
    stop: String,
    reply: mpsc::Sender<Outcome<()>>,
}

pub struct HotkeyController {
    thread_id: u32,
    tx: Mutex<mpsc::Sender<ApplyRequest>>,
}

impl HotkeyController {
    pub fn spawn(
        initial: &VoiceSettings,
        on_event: impl Fn(HotkeyEvent) + Send + 'static,
    ) -> (Self, Option<String>) {
        let (req_tx, req_rx) = mpsc::channel::<ApplyRequest>();
        let (init_tx, init_rx) = mpsc::channel::<(u32, Outcome<()>)>();
        let first = initial.clone();

        thread::spawn(move || unsafe {
            let mut msg = MSG::default();
            let _ = PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE);
            let tid = GetCurrentThreadId();
            let mut ptt_vk: Option<u32> = None;
            let mut ptt_down = false;

            let register_set = |open: &str, ptt: &str, stop: &str, ptt_vk_out: &mut Option<u32>| -> Outcome<()> {
                for id in [ID_OPEN, ID_PTT, ID_STOP] {
                    let _ = UnregisterHotKey(None, id);
                }
                *ptt_vk_out = None;
                let mut conflicts = Vec::new();
                for (id, label, spec) in [
                    (ID_OPEN, "Mở Jarvis", open),
                    (ID_PTT, "Nhấn để nói", ptt),
                    (ID_STOP, "Ngắt phát", stop),
                ] {
                    if spec.trim().is_empty() {
                        continue;
                    }
                    let (mods, vk, canonical) = parse_hotkey(spec)?;
                    if RegisterHotKey(None, id, mods, vk).is_err() {
                        conflicts.push(format!("{label} ({canonical})"));
                    } else if id == ID_PTT {
                        *ptt_vk_out = Some(vk);
                    }
                }
                if !conflicts.is_empty() {
                    return Err(format!(
                        "Phím tắt đang bị ứng dụng khác chiếm: {}.",
                        conflicts.join(", ")
                    ));
                }
                Ok(())
            };

            let init_res = register_set(
                &first.open_hotkey,
                &first.ptt_hotkey,
                &first.stop_hotkey,
                &mut ptt_vk,
            );
            let _ = init_tx.send((tid, init_res));

            loop {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == WM_QUIT {
                        for id in [ID_OPEN, ID_PTT, ID_STOP] {
                            let _ = UnregisterHotKey(None, id);
                        }
                        return;
                    }
                    if msg.message == WM_APPLY_HOTKEYS {
                        while let Ok(req) = req_rx.try_recv() {
                            ptt_down = false;
                            let res = register_set(&req.open, &req.ptt, &req.stop, &mut ptt_vk);
                            let _ = req.reply.send(res);
                        }
                    } else if msg.message == WM_HOTKEY {
                        match msg.wParam.0 as i32 {
                            ID_OPEN => on_event(HotkeyEvent::OpenWindow),
                            ID_STOP => on_event(HotkeyEvent::StopAudio),
                            ID_PTT => {
                                if !ptt_down {
                                    ptt_down = true;
                                    on_event(HotkeyEvent::PttPressed);
                                }
                            }
                            _ => {}
                        }
                    }
                }

                if ptt_down {
                    if let Some(vk) = ptt_vk {
                        let down = (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0;
                        if !down {
                            ptt_down = false;
                            on_event(HotkeyEvent::PttReleased);
                        }
                    } else {
                        ptt_down = false;
                    }
                }

                thread::sleep(Duration::from_millis(18));
            }
        });

        let (thread_id, initial_outcome) = init_rx
            .recv_timeout(Duration::from_secs(3))
            .unwrap_or((0, Err("Không khởi tạo được luồng phím tắt.".into())));
        (
            Self {
                thread_id,
                tx: Mutex::new(req_tx),
            },
            initial_outcome.err(),
        )
    }

    pub fn apply(&self, settings: &VoiceSettings) -> Outcome<()> {
        if self.thread_id == 0 {
            return Err("Luồng phím tắt chưa sẵn sàng.".into());
        }
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx
            .lock()
            .unwrap()
            .send(ApplyRequest {
                open: settings.open_hotkey.clone(),
                ptt: settings.ptt_hotkey.clone(),
                stop: settings.stop_hotkey.clone(),
                reply: reply_tx,
            })
            .map_err(|_| "Không gửi được cấu hình phím tắt.".to_owned())?;
        unsafe {
            let _ = PostThreadMessageW(self.thread_id, WM_APPLY_HOTKEYS, WPARAM(0), LPARAM(0));
        }
        reply_rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "Hết thời gian chờ đăng ký phím tắt.".to_owned())?
    }
}

impl Drop for HotkeyController {
    fn drop(&mut self) {
        if self.thread_id != 0 {
            unsafe {
                let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
    }
}

pub fn create_overlay_window(app: &AppHandle) -> tauri::Result<()> {
    let win = WebviewWindowBuilder::new(
        app,
        "overlay",
        WebviewUrl::App("index.html?overlay=1".into()),
    )
    .title("Jarvis Overlay")
    .inner_size(320.0, 54.0)
    .resizable(false)
    .maximizable(false)
    .minimizable(false)
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .focused(false)
    .visible(false)
    .build()?;

    if let Ok(hwnd) = win.hwnd() {
        configure_non_activating_hwnd(HWND(hwnd.0), true);
    }
    Ok(())
}

fn configure_non_activating_hwnd(hwnd: HWND, click_through: bool) {
    unsafe {
        let current = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let mut style = current
            | WS_EX_NOACTIVATE.0
            | WS_EX_TOOLWINDOW.0
            | WS_EX_TOPMOST.0
            | WS_EX_LAYERED.0;
        if click_through {
            style |= WS_EX_TRANSPARENT.0;
        } else {
            style &= !WS_EX_TRANSPARENT.0;
        }
        let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style as isize);
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner as *const _) as *const _,
            std::mem::size_of_val(&corner) as u32,
        );
        position_top_right(hwnd);
    }
}

fn position_top_right(hwnd: HWND) {
    unsafe {
        let mut work = RECT::default();
        let ok = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&mut work as *mut RECT) as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        let (x, y) = if ok.is_ok() && work.right > work.left {
            ((work.right - 340).max(work.left + 12), work.top + 18)
        } else {
            (1200, 24)
        };
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

pub fn set_overlay(app: &AppHandle, phase: &str, detail: impl Into<String>) {
    let payload = OverlayPayload {
        phase: phase.to_owned(),
        detail: detail.into(),
    };
    let _ = app.emit("overlay-state", payload);
    let Some(win) = app.get_webview_window("overlay") else {
        return;
    };
    let Ok(raw_hwnd) = win.hwnd() else {
        return;
    };
    let hwnd = HWND(raw_hwnd.0);
    unsafe {
        if phase == "hidden" {
            let _ = ShowWindow(hwnd, SW_HIDE);
        } else {
            position_top_right(hwnd);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
    }
}

#[allow(dead_code)]
pub fn unused_pcwstr() -> PCWSTR {
    PCWSTR::null()
}

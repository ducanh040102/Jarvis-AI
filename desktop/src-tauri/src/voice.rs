use crate::chat::Outcome;
use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::ipc::Channel;
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{Interface, PSTR},
    Win32::{
        Media::Audio::{
            eMultimedia, eRender, waveInAddBuffer, waveInClose, waveInGetDevCapsW,
            waveInGetNumDevs, waveInOpen, waveInPrepareHeader, waveInReset, waveInStart,
            waveInStop, waveInUnprepareHeader, waveOutClose, waveOutGetDevCapsW,
            waveOutGetNumDevs, waveOutOpen, waveOutPrepareHeader, waveOutReset,
            waveOutUnprepareHeader, waveOutWrite, IAudioSessionControl2, IAudioSessionManager2,
            IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, HWAVEIN, HWAVEOUT,
            MIDI_WAVE_OPEN_TYPE, WAVEFORMATEX, WAVEHDR, WAVEINCAPSW, WAVEOUTCAPSW,
            WAVE_FORMAT_PCM, WAVE_MAPPER, WHDR_DONE,
        },
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
        },
    },
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CALLBACK_NULL: MIDI_WAVE_OPEN_TYPE = MIDI_WAVE_OPEN_TYPE(0);
const TTS_WORKER_SCRIPT: &str = include_str!("tts_worker.py");
const OWW_WORKER_SCRIPT: &str = include_str!("oww_worker.py");

pub const VI_VOICES: [&str; 6] = [
    "Hải Đăng",
    "Trúc Ly",
    "Thiện Minh",
    "Mai Anh",
    "Thùy Dung",
    "Piper (Nhẹ)",
];

pub const EN_VOICES: [&str; 2] = ["English (Windows)", "Piper English"];

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceSettings {
    pub ptt_mode: String,
    pub language: String,
    pub mic: String,
    pub speaker: String,
    pub voice_vi: String,
    pub voice_en: String,
    pub speed: f32,
    pub speak_replies: String,
    pub ducking: bool,
    pub wake_word: bool,
    pub wake_engine: String,
    pub headphone_mode: bool,
    pub stt_provider: String,
    pub stt_local_model: String,
    pub stt_cloud_url: String,
    pub stt_cloud_model: String,
    pub stt_backend: String,
    pub tts_provider: String,
    pub tts_cloud_url: String,
    pub tts_cloud_model: String,
    pub tts_cloud_voice: String,
    pub idle_timeout_secs: u32,
    pub open_hotkey: String,
    pub ptt_hotkey: String,
    pub stop_hotkey: String,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            ptt_mode: "hold".into(),
            language: "vi".into(),
            mic: String::new(),
            speaker: String::new(),
            voice_vi: "Hải Đăng".into(),
            voice_en: "English (Windows)".into(),
            speed: 1.0,
            speak_replies: "voice_only".into(),
            ducking: true,
            wake_word: false,
            wake_engine: "auto".into(),
            headphone_mode: false,
            stt_provider: "local".into(),
            stt_local_model: String::new(),
            stt_cloud_url: String::new(),
            stt_cloud_model: "whisper-1".into(),
            stt_backend: "auto".into(),
            tts_provider: "auto".into(),
            tts_cloud_url: String::new(),
            tts_cloud_model: "tts-1".into(),
            tts_cloud_voice: "alloy".into(),
            idle_timeout_secs: 300,
            open_hotkey: "Ctrl+Shift+J".into(),
            ptt_hotkey: "Ctrl+Shift+Space".into(),
            stop_hotkey: "Ctrl+Shift+X".into(),
        }
    }
}

impl VoiceSettings {
    pub fn validate(&mut self) -> Outcome<()> {
        self.mic = self.mic.trim().to_owned();
        self.speaker = self.speaker.trim().to_owned();
        self.open_hotkey = self.open_hotkey.trim().to_owned();
        self.ptt_hotkey = self.ptt_hotkey.trim().to_owned();
        self.stop_hotkey = self.stop_hotkey.trim().to_owned();
        self.stt_local_model = self.stt_local_model.trim().to_owned();
        self.stt_cloud_url = self.stt_cloud_url.trim().to_owned();
        self.stt_cloud_model = self.stt_cloud_model.trim().to_owned();
        self.tts_provider = self.tts_provider.trim().to_owned();
        self.tts_cloud_url = self.tts_cloud_url.trim().to_owned();
        self.tts_cloud_model = self.tts_cloud_model.trim().to_owned();
        self.tts_cloud_voice = self.tts_cloud_voice.trim().to_owned();
        if self.stt_cloud_model.is_empty() {
            self.stt_cloud_model = "whisper-1".into();
        }
        if self.tts_provider.is_empty() {
            self.tts_provider = "auto".into();
        }
        if self.tts_cloud_model.is_empty() {
            self.tts_cloud_model = "tts-1".into();
        }
        if self.tts_cloud_voice.is_empty() {
            self.tts_cloud_voice = "alloy".into();
        }
        if !self.stt_cloud_url.is_empty() {
            self.stt_cloud_url = crate::chat::cloud_url(&self.stt_cloud_url)?
                .as_str()
                .trim_end_matches('/')
                .into();
        }
        if !self.tts_cloud_url.is_empty() {
            self.tts_cloud_url = crate::chat::cloud_url(&self.tts_cloud_url)?
                .as_str()
                .trim_end_matches('/')
                .into();
        }
        if !matches!(self.ptt_mode.as_str(), "hold" | "toggle") {
            return Err("Chế độ nhấn để nói không hợp lệ.".into());
        }
        if !matches!(self.language.as_str(), "auto" | "vi" | "en") {
            return Err("Ngôn ngữ nhận dạng không hợp lệ.".into());
        }
        if !VI_VOICES.contains(&self.voice_vi.as_str()) {
            return Err("Giọng đọc tiếng Việt không hợp lệ.".into());
        }
        if !EN_VOICES.contains(&self.voice_en.as_str()) {
            return Err("Giọng đọc tiếng Anh không hợp lệ.".into());
        }
        if !self.speed.is_finite() || !(0.6..=1.6).contains(&self.speed) {
            return Err("Tốc độ đọc phải nằm trong khoảng 0,6x đến 1,6x.".into());
        }
        if !matches!(self.speak_replies.as_str(), "voice_only" | "always" | "off") {
            return Err("Chế độ tự đọc phản hồi không hợp lệ.".into());
        }
        if !matches!(self.stt_provider.as_str(), "local" | "cloud") {
            return Err("Nguồn nhận dạng giọng nói không hợp lệ.".into());
        }
        if !matches!(
            self.tts_provider.as_str(),
            "auto" | "local_python" | "piper_standalone" | "cloud" | "sapi"
        ) {
            return Err("Nguồn giọng đọc (TTS) không hợp lệ.".into());
        }
        if !matches!(self.wake_engine.as_str(), "auto" | "openwakeword" | "whisper") {
            return Err("Bộ phát hiện từ đánh thức không hợp lệ.".into());
        }
        if !matches!(self.stt_backend.as_str(), "auto" | "vulkan" | "cpu") {
            return Err("Backend nhận dạng không hợp lệ.".into());
        }
        if self.idle_timeout_secs > 7200 {
            return Err("Thời gian chờ giải phóng bộ nhớ tối đa 7200 giây.".into());
        }
        let mut active_keys = Vec::new();
        for (label, raw) in [
            ("Mở Jarvis", &self.open_hotkey),
            ("Nhấn để nói", &self.ptt_hotkey),
            ("Ngắt phát", &self.stop_hotkey),
        ] {
            if !raw.is_empty() {
                let (_, _, canonical) = crate::overlay::parse_hotkey(raw)
                    .map_err(|e| format!("Phím tắt {label}: {e}"))?;
                if active_keys.iter().any(|existing| existing == &canonical) {
                    return Err(format!("Phím tắt {canonical} bị trùng giữa hai chức năng."));
                }
                active_keys.push(canonical);
            }
        }
        Ok(())
    }
}

#[derive(Clone, Serialize)]
pub struct AudioDevices {
    pub mics: Vec<String>,
    pub speakers: Vec<String>,
    pub vi_voices: Vec<&'static str>,
    pub en_voices: Vec<&'static str>,
}

fn wide_name(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end]).trim().to_owned()
}

pub fn list_devices() -> AudioDevices {
    let mut mics = Vec::new();
    let mut speakers = Vec::new();
    unsafe {
        let in_count = waveInGetNumDevs();
        for id in 0..in_count {
            let mut caps = WAVEINCAPSW::default();
            if waveInGetDevCapsW(
                id as usize,
                &mut caps,
                std::mem::size_of::<WAVEINCAPSW>() as u32,
            ) == 0
            {
                let pname = caps.szPname;
                let name = wide_name(&pname);
                if !name.is_empty() && !mics.contains(&name) {
                    mics.push(name);
                }
            }
        }
        let out_count = waveOutGetNumDevs();
        for id in 0..out_count {
            let mut caps = WAVEOUTCAPSW::default();
            if waveOutGetDevCapsW(
                id as usize,
                &mut caps,
                std::mem::size_of::<WAVEOUTCAPSW>() as u32,
            ) == 0
            {
                let pname = caps.szPname;
                let name = wide_name(&pname);
                if !name.is_empty() && !speakers.contains(&name) {
                    speakers.push(name);
                }
            }
        }
    }
    AudioDevices {
        mics,
        speakers,
        vi_voices: VI_VOICES.to_vec(),
        en_voices: EN_VOICES.to_vec(),
    }
}

pub fn resolve_input_device(preferred: &str) -> Outcome<u32> {
    let preferred = preferred.trim();
    if preferred.is_empty() || preferred.eq_ignore_ascii_case("default") {
        if unsafe { waveInGetNumDevs() } == 0 {
            return Err("Không phát hiện microphone nào trên Windows.".into());
        }
        return Ok(WAVE_MAPPER);
    }
    let lower = preferred.to_lowercase();
    unsafe {
        let count = waveInGetNumDevs();
        for id in 0..count {
            let mut caps = WAVEINCAPSW::default();
            if waveInGetDevCapsW(
                id as usize,
                &mut caps,
                std::mem::size_of::<WAVEINCAPSW>() as u32,
            ) == 0
            {
                let pname = caps.szPname;
                let name = wide_name(&pname).to_lowercase();
                if name == lower || lower.starts_with(&name) || name.starts_with(&lower) {
                    return Ok(id);
                }
            }
        }
    }
    Err(format!(
        "Không tìm thấy mic '{}'. Kiểm tra kết nối mic hoặc chọn Mặc định.",
        preferred
    ))
}

pub fn resolve_output_device(preferred: &str) -> u32 {
    let preferred = preferred.trim();
    if preferred.is_empty() || preferred.eq_ignore_ascii_case("default") {
        return WAVE_MAPPER;
    }
    let lower = preferred.to_lowercase();
    unsafe {
        let count = waveOutGetNumDevs();
        for id in 0..count {
            let mut caps = WAVEOUTCAPSW::default();
            if waveOutGetDevCapsW(
                id as usize,
                &mut caps,
                std::mem::size_of::<WAVEOUTCAPSW>() as u32,
            ) == 0
            {
                let pname = caps.szPname;
                let name = wide_name(&pname).to_lowercase();
                if name == lower || lower.starts_with(&name) || name.starts_with(&lower) {
                    return id;
                }
            }
        }
    }
    WAVE_MAPPER
}

#[allow(dead_code)]
#[derive(Clone, Copy)]
pub enum Earcon {
    Start,
    Stop,
    Cancel,
}

pub fn earcon_pcm(kind: Earcon) -> (u32, Vec<i16>) {
    let sr = 24_000u32;
    let segments: &[(f32, usize)] = match kind {
        Earcon::Start => &[(523.25, 1_300), (659.25, 1_700)],
        Earcon::Stop => &[(659.25, 1_200), (493.88, 1_500)],
        Earcon::Cancel => &[(330.0, 1_100), (0.0, 500), (277.18, 1_300)],
    };
    let mut out = Vec::with_capacity(3_600);
    for &(freq, len) in segments {
        for i in 0..len {
            if freq <= 0.0 {
                out.push(0);
                continue;
            }
            let env = if i < 240 {
                i as f32 / 240.0
            } else if i + 360 > len {
                (len - i) as f32 / 360.0
            } else {
                1.0
            };
            let t = i as f32 / sr as f32;
            let sample = (t * freq * std::f32::consts::TAU).sin() * 3_400.0 * env;
            out.push(sample as i16);
        }
    }
    (sr, out)
}

pub fn resample_speed(pcm: &[i16], speed: f32) -> Vec<i16> {
    if (speed - 1.0).abs() < 0.03 || pcm.len() < 4 {
        return pcm.to_vec();
    }
    let out_len = ((pcm.len() as f32) / speed).max(1.0) as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = (i as f32) * speed;
        let idx = (pos as usize).min(pcm.len() - 1);
        let frac = pos - (idx as f32);
        let next = (idx + 1).min(pcm.len() - 1);
        let interp = (pcm[idx] as f32) * (1.0 - frac) + (pcm[next] as f32) * frac;
        out.push(interp.clamp(-32768.0, 32767.0) as i16);
    }
    out
}

fn now_epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Default)]
pub struct PlaybackManager {
    generation: AtomicU64,
    active_handle: Mutex<Option<usize>>,
    cooldown_until_ms: AtomicU64,
}

impl PlaybackManager {
    pub fn next_generation(&self) -> u64 {
        self.stop();
        self.generation.load(Ordering::SeqCst)
    }

    pub fn current_generation(&self) -> u64 {
        self.generation.load(Ordering::SeqCst)
    }

    pub fn stop(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        if let Some(raw) = *self.active_handle.lock().unwrap() {
            unsafe {
                let _ = waveOutReset(HWAVEOUT(raw as *mut _));
            }
        }
    }

    pub fn is_speaking_or_cooling(&self) -> bool {
        self.active_handle.lock().unwrap().is_some()
            || now_epoch_ms() < self.cooldown_until_ms.load(Ordering::SeqCst)
    }

    pub fn is_actively_speaking(&self) -> bool {
        self.active_handle.lock().unwrap().is_some()
    }

    pub fn play_earcon(&self, speaker: &str, kind: Earcon) {
        let device_id = resolve_output_device(speaker);
        let (sr, samples) = earcon_pcm(kind);
        thread::spawn(move || {
            let _ = play_pcm_blocking(device_id, sr, &samples, None, None);
        });
    }

    pub fn play_stream_rx(
        &self,
        speaker: &str,
        speed: f32,
        gen: u64,
        rx: std::sync::mpsc::Receiver<(u32, Vec<i16>)>,
    ) -> Outcome<()> {
        let device_id = resolve_output_device(speaker);
        let mut current_sr = 0u32;
        let mut hwo = HWAVEOUT::default();
        let mut in_flight: Vec<(Box<WAVEHDR>, Box<[u8]>)> = Vec::new();

        let close_device = |hwo: &mut HWAVEOUT,
                            in_flight: &mut Vec<(Box<WAVEHDR>, Box<[u8]>)>,
                            mgr: &PlaybackManager| {
            if !hwo.0.is_null() {
                unsafe {
                    while in_flight.iter().any(|(hdr, _)| (hdr.dwFlags & WHDR_DONE) == 0) {
                        if mgr.generation.load(Ordering::SeqCst) != gen {
                            let _ = waveOutReset(*hwo);
                            break;
                        }
                        thread::sleep(Duration::from_millis(12));
                    }
                    let _ = waveOutReset(*hwo);
                    for (mut hdr, _buf) in in_flight.drain(..) {
                        let _ = waveOutUnprepareHeader(
                            *hwo,
                            &mut *hdr,
                            std::mem::size_of::<WAVEHDR>() as u32,
                        );
                    }
                    let _ = waveOutClose(*hwo);
                }
                *mgr.active_handle.lock().unwrap() = None;
                mgr.cooldown_until_ms
                    .store(now_epoch_ms() + 380, Ordering::SeqCst);
                *hwo = HWAVEOUT::default();
            }
        };

        while let Ok((sr, raw_pcm)) = rx.recv() {
            if self.generation.load(Ordering::SeqCst) != gen {
                break;
            }
            if raw_pcm.is_empty() {
                continue;
            }
            let scaled = resample_speed(&raw_pcm, speed);
            if scaled.is_empty() {
                continue;
            }
            if current_sr != sr || hwo.0.is_null() {
                close_device(&mut hwo, &mut in_flight, self);
                let fmt = pcm_format(sr);
                let mut opened = HWAVEOUT::default();
                let rc = unsafe {
                    waveOutOpen(
                        Some(&mut opened),
                        device_id,
                        &fmt,
                        None,
                        None,
                        CALLBACK_NULL,
                    )
                };
                if rc != 0 {
                    return Err("Không mở được thiết bị loa đã chọn.".into());
                }
                hwo = opened;
                current_sr = sr;
                *self.active_handle.lock().unwrap() = Some(hwo.0 as usize);
            }

            unsafe {
                let mut idx = 0;
                while idx < in_flight.len() {
                    if (in_flight[idx].0.dwFlags & WHDR_DONE) != 0 {
                        let (mut hdr, _buf) = in_flight.remove(idx);
                        let _ = waveOutUnprepareHeader(
                            hwo,
                            &mut *hdr,
                            std::mem::size_of::<WAVEHDR>() as u32,
                        );
                    } else {
                        idx += 1;
                    }
                }
            }

            let mut bytes = Vec::with_capacity(scaled.len() * 2);
            for sample in scaled {
                bytes.extend_from_slice(&sample.to_le_bytes());
            }
            let mut boxed_bytes = bytes.into_boxed_slice();
            let mut hdr = Box::new(WAVEHDR {
                lpData: PSTR(boxed_bytes.as_mut_ptr()),
                dwBufferLength: boxed_bytes.len() as u32,
                ..Default::default()
            });
            unsafe {
                if waveOutPrepareHeader(hwo, &mut *hdr, std::mem::size_of::<WAVEHDR>() as u32) == 0
                {
                    if waveOutWrite(hwo, &mut *hdr, std::mem::size_of::<WAVEHDR>() as u32) == 0 {
                        in_flight.push((hdr, boxed_bytes));
                    } else {
                        let _ = waveOutUnprepareHeader(
                            hwo,
                            &mut *hdr,
                            std::mem::size_of::<WAVEHDR>() as u32,
                        );
                    }
                }
            }
        }

        close_device(&mut hwo, &mut in_flight, self);
        Ok(())
    }
}

fn pcm_format(sample_rate: u32) -> WAVEFORMATEX {
    WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 1,
        nSamplesPerSec: sample_rate,
        nAvgBytesPerSec: sample_rate * 2,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    }
}

fn play_pcm_blocking(
    device_id: u32,
    sample_rate: u32,
    samples: &[i16],
    active_slot: Option<&Mutex<Option<usize>>>,
    cancel: Option<&AtomicBool>,
) -> Outcome<()> {
    if samples.is_empty() {
        return Ok(());
    }
    let fmt = pcm_format(sample_rate);
    let mut hwo = HWAVEOUT::default();
    unsafe {
        if waveOutOpen(Some(&mut hwo), device_id, &fmt, None, None, CALLBACK_NULL) != 0 {
            return Err("Không mở được loa để phát âm thanh.".into());
        }
        if let Some(slot) = active_slot {
            *slot.lock().unwrap() = Some(hwo.0 as usize);
        }
        let mut bytes = Vec::with_capacity(samples.len() * 2);
        for &s in samples {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        let mut boxed = bytes.into_boxed_slice();
        let mut hdr = WAVEHDR {
            lpData: PSTR(boxed.as_mut_ptr()),
            dwBufferLength: boxed.len() as u32,
            ..Default::default()
        };
        if waveOutPrepareHeader(hwo, &mut hdr, std::mem::size_of::<WAVEHDR>() as u32) == 0 {
            if waveOutWrite(hwo, &mut hdr, std::mem::size_of::<WAVEHDR>() as u32) == 0 {
                while (hdr.dwFlags & WHDR_DONE) == 0 {
                    if cancel.is_some_and(|flag| flag.load(Ordering::SeqCst)) {
                        let _ = waveOutReset(hwo);
                        break;
                    }
                    thread::sleep(Duration::from_millis(12));
                }
            }
            let _ = waveOutReset(hwo);
            let _ = waveOutUnprepareHeader(hwo, &mut hdr, std::mem::size_of::<WAVEHDR>() as u32);
        }
        if let Some(slot) = active_slot {
            *slot.lock().unwrap() = None;
        }
        let _ = waveOutClose(hwo);
    }
    Ok(())
}

pub struct DuckGuard {
    saved: Vec<(u32, f32, f32)>,
}

impl DuckGuard {
    pub fn engage(enabled: bool) -> Self {
        if !enabled {
            return Self { saved: Vec::new() };
        }
        let mut saved = Vec::new();
        let self_pid = std::process::id();
        unsafe {
            if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                return Self { saved };
            }
            let _ = (|| -> windows::core::Result<()> {
                let enumerator: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
                let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
                let sessions = manager.GetSessionEnumerator()?;
                for idx in 0..sessions.GetCount()? {
                    let session = sessions.GetSession(idx)?;
                    let control: IAudioSessionControl2 = session.cast()?;
                    let pid = control.GetProcessId()?;
                    if pid == 0 || pid == self_pid {
                        continue;
                    }
                    let simple: ISimpleAudioVolume = session.cast()?;
                    if simple.GetMute()?.as_bool() {
                        continue;
                    }
                    let current = simple.GetMasterVolume()?;
                    if current > 0.22 {
                        let ducked = (current * 0.25).max(0.08);
                        if simple.SetMasterVolume(ducked, std::ptr::null()).is_ok() {
                            saved.push((pid, current, ducked));
                        }
                    }
                }
                Ok(())
            })();
            CoUninitialize();
        }
        Self { saved }
    }
}

impl Drop for DuckGuard {
    fn drop(&mut self) {
        if self.saved.is_empty() {
            return;
        }
        unsafe {
            if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                return;
            }
            let _ = (|| -> windows::core::Result<()> {
                let enumerator: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
                let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
                let sessions = manager.GetSessionEnumerator()?;
                for idx in 0..sessions.GetCount()? {
                    let session = sessions.GetSession(idx)?;
                    let control: IAudioSessionControl2 = session.cast()?;
                    let pid = control.GetProcessId()?;
                    if let Some(&(_, orig, ducked)) =
                        self.saved.iter().find(|&&(p, _, _)| p == pid)
                    {
                        let simple: ISimpleAudioVolume = session.cast()?;
                        if let Ok(now_vol) = simple.GetMasterVolume() {
                            if (now_vol - ducked).abs() < 0.06 {
                                let _ = simple.SetMasterVolume(orig, std::ptr::null());
                            }
                        }
                    }
                }
                Ok(())
            })();
            CoUninitialize();
        }
    }
}

pub fn remove_dc_offset(samples: &mut [i16]) {
    if samples.is_empty() {
        return;
    }
    let sum: i64 = samples.iter().map(|&s| s as i64).sum();
    let mean = (sum as f64 / samples.len() as f64).round();
    if mean.abs() < 1.0 {
        return;
    }
    let offset = mean as i32;
    for s in samples.iter_mut() {
        *s = (*s as i32 - offset).clamp(-32768, 32767) as i16;
    }
}

pub fn downsample_pcm_to_16k(sample_rate: u32, samples: &[i16]) -> (u32, Vec<i16>) {
    if sample_rate <= 16_000 || samples.is_empty() {
        return (sample_rate, samples.to_vec());
    }
    if sample_rate == 48_000 {
        let mut out = Vec::with_capacity(samples.len() / 3);
        for trio in samples.chunks_exact(3) {
            let avg = (trio[0] as i32 + trio[1] as i32 + trio[2] as i32) / 3;
            out.push(avg as i16);
        }
        return (16_000, out);
    }
    if sample_rate == 32_000 {
        let mut out = Vec::with_capacity(samples.len() / 2);
        for pair in samples.chunks_exact(2) {
            let avg = (pair[0] as i32 + pair[1] as i32) / 2;
            out.push(avg as i16);
        }
        return (16_000, out);
    }
    let ratio = sample_rate as f64 / 16_000.0;
    let out_len = ((samples.len() as f64) / ratio).floor() as usize;
    if out_len == 0 {
        return (16_000, Vec::new());
    }
    let mut out = Vec::with_capacity(out_len);
    let last = samples.len() - 1;
    for i in 0..out_len {
        let pos = (i as f64) * ratio;
        let idx = (pos as usize).min(last);
        let frac = (pos - idx as f64) as f32;
        let next = (idx + 1).min(last);
        let val = (samples[idx] as f32) * (1.0 - frac) + (samples[next] as f32) * frac;
        out.push(val.round().clamp(-32768.0, 32767.0) as i16);
    }
    (16_000, out)
}

pub fn frame_rms(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples
        .iter()
        .map(|&v| {
            let f = v as f64;
            f * f
        })
        .sum();
    (sum / samples.len() as f64).sqrt() as f32
}

pub fn encode_wav(sample_rate: u32, samples: &[i16]) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let byte_rate = sample_rate * 2;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
}

pub fn prepare_speech_pcm(sample_rate: u32, raw: &[i16]) -> Vec<i16> {
    if raw.is_empty() {
        return Vec::new();
    }
    let mut buf = raw.to_vec();
    remove_dc_offset(&mut buf);

    let window = (sample_rate as usize / 50).max(1); // 20 ms window
    let total_windows = buf.len() / window;
    let mut rms_values = Vec::with_capacity(total_windows);
    for w in 0..total_windows {
        let slice = &buf[w * window..(w + 1) * window];
        rms_values.push(frame_rms(slice));
    }
    let noise_floor = if rms_values.is_empty() {
        0.0
    } else {
        let mut sorted = rms_values.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        sorted[sorted.len() / 5]
    };
    let voice_thresh = (noise_floor * 2.2).clamp(40.0, 350.0);

    let mut first_voice = None;
    let mut last_voice = None;
    for (w, &rms) in rms_values.iter().enumerate() {
        if rms >= voice_thresh {
            if first_voice.is_none() {
                first_voice = Some(w);
            }
            last_voice = Some(w);
        }
    }
    let trimmed = match (first_voice, last_voice) {
        (Some(f), Some(l)) => {
            let pre_pad = 14usize; // 280 ms pre-roll to preserve initial Vietnamese consonants
            let post_pad = 16usize; // 320 ms post-roll
            let start = f.saturating_sub(pre_pad) * window;
            let end = ((l + 1 + post_pad) * window).min(buf.len());
            &buf[start..end]
        }
        _ => buf.as_slice(),
    };
    let peak = trimmed
        .iter()
        .map(|&x| (x as i32).abs())
        .max()
        .unwrap_or(0);
    if (120..16_000).contains(&peak) {
        let gain = (16_000.0 / peak as f32).min(8.0);
        trimmed
            .iter()
            .map(|&x| ((x as f32) * gain).round().clamp(-32767.0, 32767.0) as i16)
            .collect()
    } else {
        trimmed.to_vec()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureOutcome {
    Captured(Vec<u8>),
    Cancelled,
    TooQuiet,
}

pub fn record_utterance(
    mic_name: &str,
    stop_signal: &AtomicBool,
    cancel_signal: &AtomicBool,
    auto_vad_stop: bool,
    max_duration: Duration,
) -> Outcome<CaptureOutcome> {
    let device_id = resolve_input_device(mic_name)?;
    let mut hwi = HWAVEIN::default();
    let mut sample_rate = 48_000u32;
    let mut opened = false;
    for candidate_sr in [48_000u32, 44_100, 16_000] {
        let fmt = pcm_format(candidate_sr);
        let rc = unsafe {
            waveInOpen(
                Some(&mut hwi),
                device_id,
                &fmt,
                None,
                None,
                CALLBACK_NULL,
            )
        };
        if rc == 0 {
            sample_rate = candidate_sr;
            opened = true;
            break;
        }
    }
    if !opened {
        return Err("Không mở được microphone. Kiểm tra quyền Microphone của Windows.".into());
    }

    struct CaptureGuard {
        hwi: HWAVEIN,
        buffers: Vec<(Box<WAVEHDR>, Box<[u8]>)>,
    }
    impl Drop for CaptureGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = waveInStop(self.hwi);
                let _ = waveInReset(self.hwi);
                for (mut hdr, _buf) in self.buffers.drain(..) {
                    let _ = waveInUnprepareHeader(
                        self.hwi,
                        &mut *hdr,
                        std::mem::size_of::<WAVEHDR>() as u32,
                    );
                }
                let _ = waveInClose(self.hwi);
            }
        }
    }

    let frame_bytes = (sample_rate as usize / 20) * 2; // 50 ms @ sample_rate PCM16
    let mut guard = CaptureGuard {
        hwi,
        buffers: Vec::with_capacity(16),
    };
    unsafe {
        for _ in 0..16 {
            let mut raw = vec![0u8; frame_bytes].into_boxed_slice();
            let mut hdr = Box::new(WAVEHDR {
                lpData: PSTR(raw.as_mut_ptr()),
                dwBufferLength: raw.len() as u32,
                ..Default::default()
            });
            if waveInPrepareHeader(hwi, &mut *hdr, std::mem::size_of::<WAVEHDR>() as u32) != 0
                || waveInAddBuffer(hwi, &mut *hdr, std::mem::size_of::<WAVEHDR>() as u32) != 0
            {
                return Err("Không khởi tạo được bộ đệm thu âm.".into());
            }
            guard.buffers.push((hdr, raw));
        }
        if waveInStart(hwi) != 0 {
            return Err("Không bắt đầu thu âm được từ microphone.".into());
        }
    }

    let started = Instant::now();
    let mut stop_seen_at: Option<Instant> = None;
    let mut pcm = Vec::with_capacity(sample_rate as usize * 8);
    let mut ambient_rms = 28.0f32;
    let mut speech_frames = 0u32;
    let mut silence_ms = 0u32;
    let mut max_peak = 0i32;
    let buf_count = guard.buffers.len();
    let mut next_buf = 0usize;

    while started.elapsed() < max_duration {
        if cancel_signal.load(Ordering::SeqCst) {
            return Ok(CaptureOutcome::Cancelled);
        }
        if stop_signal.load(Ordering::SeqCst) && stop_seen_at.is_none() {
            stop_seen_at = Some(Instant::now());
        }
        let tail_done = stop_seen_at.is_some_and(|t| t.elapsed() >= Duration::from_millis(220));
        let mut got_frame = false;
        let mut checked = 0usize;
        while checked < buf_count {
            let (hdr, raw) = &mut guard.buffers[next_buf];
            if (hdr.dwFlags & WHDR_DONE) == 0 {
                break;
            }
            got_frame = true;
            checked += 1;
            let recorded = (hdr.dwBytesRecorded as usize).min(raw.len()) & !1;
            if recorded > 0 {
                let start_idx = pcm.len();
                for chunk in raw[..recorded].chunks_exact(2) {
                    pcm.push(i16::from_le_bytes([chunk[0], chunk[1]]));
                }
                remove_dc_offset(&mut pcm[start_idx..]);
                let frame = &pcm[start_idx..];
                let frame_peak = frame.iter().map(|&s| (s as i32).abs()).max().unwrap_or(0);
                max_peak = max_peak.max(frame_peak);
                let rms = frame_rms(frame);
                let onset_gate = (ambient_rms * 2.2).clamp(45.0, 420.0);
                let sustain_gate = (ambient_rms * 1.5).clamp(35.0, 300.0);
                let is_speech = if speech_frames == 0 {
                    rms >= onset_gate && frame_peak >= 140
                } else {
                    rms >= sustain_gate && frame_peak >= 110
                };
                if is_speech {
                    speech_frames += 1;
                    silence_ms = 0;
                } else if speech_frames == 0 {
                    ambient_rms = (ambient_rms * 0.88 + rms.min(200.0) * 0.12).clamp(10.0, 200.0);
                } else {
                    silence_ms += 50;
                }
            }
            if !tail_done {
                unsafe {
                    hdr.dwBytesRecorded = 0;
                    let _ = waveInAddBuffer(
                        guard.hwi,
                        &mut **hdr,
                        std::mem::size_of::<WAVEHDR>() as u32,
                    );
                }
            }
            next_buf = (next_buf + 1) % buf_count;
        }
        if tail_done {
            break;
        }
        if auto_vad_stop && speech_frames >= 3 && silence_ms >= 850 {
            break;
        }
        if !got_frame {
            thread::sleep(Duration::from_millis(14));
        }
    }

    drop(guard);
    if cancel_signal.load(Ordering::SeqCst) {
        return Ok(CaptureOutcome::Cancelled);
    }
    let min_samples = (sample_rate as usize) / 7;
    if pcm.len() < min_samples {
        return Ok(CaptureOutcome::TooQuiet);
    }
    let has_usable_audio = if auto_vad_stop {
        speech_frames > 0 && max_peak >= 140
    } else {
        speech_frames > 0 || max_peak >= 120
    };
    if !has_usable_audio {
        return Ok(CaptureOutcome::TooQuiet);
    }
    let normalized = prepare_speech_pcm(sample_rate, &pcm);
    if normalized.is_empty() {
        return Ok(CaptureOutcome::TooQuiet);
    }
    let (out_sr, pcm16k) = downsample_pcm_to_16k(sample_rate, &normalized);
    Ok(CaptureOutcome::Captured(encode_wav(out_sr, &pcm16k)))
}

/// Strict passive wake-word capture with adaptive noise floor so ambient hum/clicks never trigger.
pub fn record_wake_candidate(
    mic_name: &str,
    abort_signal: &AtomicBool,
    restart_signal: &AtomicBool,
    max_duration: Duration,
) -> Outcome<Option<Vec<u8>>> {
    let device_id = resolve_input_device(mic_name)?;
    let mut hwi = HWAVEIN::default();
    let mut sample_rate = 48_000u32;
    let mut opened = false;
    for candidate_sr in [48_000u32, 44_100, 16_000] {
        let fmt = pcm_format(candidate_sr);
        let rc = unsafe {
            waveInOpen(
                Some(&mut hwi),
                device_id,
                &fmt,
                None,
                None,
                CALLBACK_NULL,
            )
        };
        if rc == 0 {
            sample_rate = candidate_sr;
            opened = true;
            break;
        }
    }
    if !opened {
        return Ok(None);
    }

    struct WakeGuard {
        hwi: HWAVEIN,
        buffers: Vec<(Box<WAVEHDR>, Box<[u8]>)>,
    }
    impl Drop for WakeGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = waveInStop(self.hwi);
                let _ = waveInReset(self.hwi);
                for (mut hdr, _buf) in self.buffers.drain(..) {
                    let _ = waveInUnprepareHeader(
                        self.hwi,
                        &mut *hdr,
                        std::mem::size_of::<WAVEHDR>() as u32,
                    );
                }
                let _ = waveInClose(self.hwi);
            }
        }
    }

    let frame_bytes = (sample_rate as usize / 20) * 2;
    let mut guard = WakeGuard {
        hwi,
        buffers: Vec::with_capacity(12),
    };
    unsafe {
        for _ in 0..12 {
            let mut raw = vec![0u8; frame_bytes].into_boxed_slice();
            let mut hdr = Box::new(WAVEHDR {
                lpData: PSTR(raw.as_mut_ptr()),
                dwBufferLength: raw.len() as u32,
                ..Default::default()
            });
            if waveInPrepareHeader(hwi, &mut *hdr, std::mem::size_of::<WAVEHDR>() as u32) != 0
                || waveInAddBuffer(hwi, &mut *hdr, std::mem::size_of::<WAVEHDR>() as u32) != 0
            {
                return Ok(None);
            }
            guard.buffers.push((hdr, raw));
        }
        if waveInStart(hwi) != 0 {
            return Ok(None);
        }
    }

    let started = Instant::now();
    let hard_max = max_duration + Duration::from_secs(3);
    let mut pcm = Vec::with_capacity(sample_rate as usize * 8);
    let mut ambient_rms = 30.0f32;
    let mut onset_frames = 0u32;
    let mut voiced_frames = 0u32;
    let mut max_peak = 0i32;
    let mut silence_ms = 0u32;
    let max_pre = sample_rate as usize / 2;
    let buf_count = guard.buffers.len();
    let mut next_buf = 0usize;

    while started.elapsed() < max_duration || (voiced_frames > 0 && started.elapsed() < hard_max) {
        if abort_signal.load(Ordering::SeqCst) || restart_signal.load(Ordering::SeqCst) {
            return Ok(None);
        }
        let mut got_frame = false;
        let mut checked = 0usize;
        while checked < buf_count {
            let (hdr, raw) = &mut guard.buffers[next_buf];
            if (hdr.dwFlags & WHDR_DONE) == 0 {
                break;
            }
            got_frame = true;
            checked += 1;
            let recorded = (hdr.dwBytesRecorded as usize).min(raw.len()) & !1;
            if recorded > 0 {
                let start_idx = pcm.len();
                for chunk in raw[..recorded].chunks_exact(2) {
                    pcm.push(i16::from_le_bytes([chunk[0], chunk[1]]));
                }
                remove_dc_offset(&mut pcm[start_idx..]);
                let frame = &pcm[start_idx..];
                let frame_peak = frame.iter().map(|&s| (s as i32).abs()).max().unwrap_or(0);
                let rms = frame_rms(frame);
                let onset_gate = (ambient_rms * 2.0).clamp(65.0, 480.0);
                let sustain_gate = (ambient_rms * 1.4).clamp(48.0, 340.0);
                let is_onset = rms >= onset_gate && frame_peak >= 220;
                let is_sustain = voiced_frames > 0 && rms >= sustain_gate && frame_peak >= 160;
                if is_onset || is_sustain {
                    if is_onset {
                        onset_frames += 1;
                    }
                    voiced_frames += 1;
                    max_peak = max_peak.max(frame_peak);
                    silence_ms = 0;
                } else if voiced_frames == 0 {
                    ambient_rms = (ambient_rms * 0.90 + rms.min(220.0) * 0.10).clamp(10.0, 220.0);
                    // Keep ~500 ms pre-roll so fast "Hey" onset is never clipped
                    if pcm.len() > max_pre * 2 {
                        let drain_n = pcm.len() - max_pre;
                        pcm.drain(..drain_n);
                    }
                } else {
                    silence_ms += 50;
                    // Recover from brief 1-2 frame clicks/transients instead of stalling the window
                    if (onset_frames < 2 || voiced_frames < 3) && silence_ms >= 350 {
                        onset_frames = 0;
                        voiced_frames = 0;
                        max_peak = 0;
                        silence_ms = 0;
                        if pcm.len() > max_pre {
                            let drain_n = pcm.len() - max_pre;
                            pcm.drain(..drain_n);
                        }
                    }
                }
            }
            unsafe {
                hdr.dwBytesRecorded = 0;
                let _ = waveInAddBuffer(
                    guard.hwi,
                    &mut **hdr,
                    std::mem::size_of::<WAVEHDR>() as u32,
                );
            }
            next_buf = (next_buf + 1) % buf_count;
        }
        // Cut quickly (~280 ms pause) once speech has started so wake response feels snappy
        if onset_frames >= 2 && voiced_frames >= 3 && silence_ms >= 280 {
            break;
        }
        if !got_frame {
            thread::sleep(Duration::from_millis(14));
        }
    }

    drop(guard);
    // Require >= 150 ms of speech with >= 2 onset frames so mouse clicks & room hum are ignored,
    // while quiet USB mics and natural-speed "Hey Jarvis" pass reliably.
    if abort_signal.load(Ordering::SeqCst)
        || restart_signal.load(Ordering::SeqCst)
        || onset_frames < 2
        || voiced_frames < 3
        || max_peak < 280
    {
        return Ok(None);
    }
    let prepared = prepare_speech_pcm(sample_rate, &pcm);
    if prepared.is_empty() {
        return Ok(None);
    }
    let (out_sr, pcm16k) = downsample_pcm_to_16k(sample_rate, &prepared);
    Ok(Some(encode_wav(out_sr, &pcm16k)))
}

pub fn clean_for_speech(raw: &str) -> String {
    let mut without_code = String::with_capacity(raw.len());
    let mut in_fence = false;
    let mut had_fence = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            had_fence = true;
            continue;
        }
        if in_fence {
            continue;
        }
        if trimmed.starts_with('|') && trimmed.ends_with('|') && trimmed.contains("---") {
            continue;
        }
        without_code.push_str(line);
        without_code.push('\n');
    }

    let mut out = String::with_capacity(without_code.len());
    let chars: Vec<char> = without_code.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        // Convert markdown link [label](url) -> label
        if chars[i] == '[' {
            if let Some(close_bracket) = chars[i + 1..].iter().position(|&c| c == ']') {
                let mid = i + 1 + close_bracket;
                if mid + 1 < chars.len() && chars[mid + 1] == '(' {
                    if let Some(close_paren) = chars[mid + 2..].iter().position(|&c| c == ')') {
                        let label: String = chars[i + 1..mid].iter().collect();
                        out.push_str(&label);
                        i = mid + 2 + close_paren + 1;
                        continue;
                    }
                }
            }
        }
        // Skip raw http(s):// URLs
        let tail: String = chars[i.. (i + 8).min(chars.len())].iter().collect();
        if tail.starts_with("https://") || tail.starts_with("http://") {
            while i < chars.len() && !chars[i].is_whitespace() && chars[i] != ')' {
                i += 1;
            }
            continue;
        }
        let ch = chars[i];
        if !matches!(ch, '*' | '`' | '#' | '|') {
            out.push(ch);
        }
        i += 1;
    }

    let collapsed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() && had_fence {
        "Nội dung mã nguồn đã hiển thị trong cửa sổ trò chuyện.".into()
    } else {
        collapsed
    }
}

pub fn detect_speech_lang(text: &str, hint: &str) -> &'static str {
    if hint == "en" {
        return "en";
    }
    let has_vi_diacritic = text.chars().any(|c| {
        ('\u{00C0}'..='\u{024F}').contains(&c) || ('\u{1E00}'..='\u{1EFF}').contains(&c)
    });
    if has_vi_diacritic {
        return "vi";
    }
    if hint == "vi" {
        return "vi";
    }
    let lower = text.to_lowercase();
    let vi_words = [" của ", " trong ", " không ", " được ", " hiện tại ", " phần trăm "];
    if vi_words.iter().any(|w| lower.contains(w)) {
        "vi"
    } else {
        "en"
    }
}

fn is_word_boundary(ch: char) -> bool {
    ch.is_whitespace() || ",.!?:;-()[]\"'…“”/".contains(ch)
}

fn find_alias_span(lower: &str, aliases: &[&str]) -> Option<(usize, usize)> {
    for &alias in aliases {
        let mut search_from = 0usize;
        while let Some(rel) = lower[search_from..].find(alias) {
            let start = search_from + rel;
            let end = start + alias.len();
            let left_ok = start == 0
                || lower[..start]
                    .chars()
                    .next_back()
                    .is_some_and(is_word_boundary);
            let right_ok = end == lower.len()
                || lower[end..].chars().next().is_some_and(is_word_boundary);
            if left_ok && right_ok {
                return Some((start, end));
            }
            search_from = start + alias.chars().next().map_or(1, char::len_utf8);
        }
    }
    None
}

fn strip_leading_greeting(text: &str, greetings: &[&str]) -> String {
    let mut cur = text
        .trim()
        .trim_matches(|c: char| is_word_boundary(c))
        .trim();
    loop {
        let lower = cur.to_lowercase();
        let mut stripped = false;
        for &g in greetings {
            if let Some(rest) = lower.strip_prefix(g) {
                if rest.is_empty() || rest.chars().next().is_some_and(is_word_boundary) {
                    let byte_off = cur
                        .char_indices()
                        .nth(g.chars().count())
                        .map(|(i, _)| i)
                        .unwrap_or(cur.len());
                    cur = cur[byte_off..]
                        .trim_start_matches(is_word_boundary)
                        .trim();
                    stripped = true;
                    break;
                }
            }
        }
        if !stripped {
            break;
        }
    }
    cur.to_owned()
}

fn strip_trailing_greeting(text: &str, greetings: &[&str]) -> String {
    let mut cur = text
        .trim()
        .trim_matches(|c: char| is_word_boundary(c))
        .trim();
    loop {
        let lower = cur.to_lowercase();
        let mut stripped = false;
        for &g in greetings {
            if let Some(head) = lower.strip_suffix(g) {
                if head.is_empty() || head.chars().next_back().is_some_and(is_word_boundary) {
                    let keep_chars = cur.chars().count().saturating_sub(g.chars().count());
                    let byte_end = cur
                        .char_indices()
                        .nth(keep_chars)
                        .map(|(i, _)| i)
                        .unwrap_or(cur.len());
                    cur = cur[..byte_end]
                        .trim_end_matches(is_word_boundary)
                        .trim();
                    stripped = true;
                    break;
                }
            }
        }
        if !stripped {
            break;
        }
    }
    cur.to_owned()
}

fn strip_leading_oi(text: &str) -> String {
    let cur = text.trim().trim_start_matches(is_word_boundary).trim();
    let lower = cur.to_lowercase();
    if let Some(after_oi) = lower.strip_prefix("ơi") {
        if after_oi.is_empty() || after_oi.chars().next().is_some_and(is_word_boundary) {
            let oi_offset = cur
                .char_indices()
                .nth("ơi".chars().count())
                .map(|(idx, _)| idx)
                .unwrap_or(cur.len());
            return cur[oi_offset..]
                .trim_start_matches(is_word_boundary)
                .trim()
                .to_owned();
        }
    }
    cur.to_owned()
}

pub fn extract_wake_command(transcript: &str) -> Option<String> {
    let trimmed = transcript
        .trim()
        .trim_matches(|c: char| c.is_ascii_punctuation() || "…“”".contains(c))
        .trim();
    if trimmed.is_empty() || is_whisper_hallucination(trimmed) {
        return None;
    }

    let greetings = [
        "hey", "hei", "hi", "hai", "ok", "okay", "hây", "hêy", "hay", "ây", "ay", "êy", "hê",
        "he", "hầy", "hẩy", "hơi", "này", "nè", "ê", "e", "alo", "hello", "chào", "ừ", "à", "ờ",
        "ờm", "ồ", "um", "uh", "well",
    ];
    // Core Jarvis aliases: trigger flexibly anywhere in the utterance (even standalone "Jarvis").
    let core_aliases = [
        "heyjarvis", "heijarvis", "heijavil", "heyjavis", "heijavis", "hayjarvis", "okjarvis",
        "hijarvis", "naija rvis", "jarvis's", "jarrvis", "jarvist", "jarvish", "jarvis", "javist",
        "jarves", "jarvil", "javis", "javil", "jarvi", "javi", "ja rvis", "jar vis", "ja vis",
        "hrvis", "harvis", "chavis", "giavis", "charvis",
    ];
    // Loose phonetic aliases: require a greeting before or "ơi" after to avoid accidental triggers.
    let loose_aliases = [
        "gia vít", "da vít", "ja vít", "gia vịt", "giá vít", "gia vị", "cha vịt", "cha vít",
        "chà vít", "da vịt", "da vị", "travis", "davis",
    ];

    let lower = trimmed.to_lowercase();

    // 1. Flexible match: any core Jarvis alias anywhere in the sentence.
    if let Some((start_b, end_b)) = find_alias_span(&lower, &core_aliases) {
        let start_chars = lower[..start_b].chars().count();
        let end_chars = lower[..end_b].chars().count();
        let orig_start = trimmed
            .char_indices()
            .nth(start_chars)
            .map(|(i, _)| i)
            .unwrap_or(trimmed.len());
        let orig_end = trimmed
            .char_indices()
            .nth(end_chars)
            .map(|(i, _)| i)
            .unwrap_or(trimmed.len());

        let before = strip_trailing_greeting(&trimmed[..orig_start], &greetings);
        let before = strip_leading_greeting(&before, &greetings);
        let after = strip_leading_oi(&trimmed[orig_end..]);

        let combined = match (before.is_empty(), after.is_empty()) {
            (true, true) => String::new(),
            (true, false) => after,
            (false, true) => before,
            (false, false) => format!("{before} {after}"),
        };
        return Some(combined);
    }

    // 2. Loose phonetic alias match: requires greeting right before or "ơi" right after.
    if let Some((start_b, end_b)) = find_alias_span(&lower, &loose_aliases) {
        let start_chars = lower[..start_b].chars().count();
        let end_chars = lower[..end_b].chars().count();
        let orig_start = trimmed
            .char_indices()
            .nth(start_chars)
            .map(|(i, _)| i)
            .unwrap_or(trimmed.len());
        let orig_end = trimmed
            .char_indices()
            .nth(end_chars)
            .map(|(i, _)| i)
            .unwrap_or(trimmed.len());

        let raw_before = trimmed[..orig_start].trim_end_matches(is_word_boundary).trim();
        let before_stripped = strip_trailing_greeting(raw_before, &greetings);
        let had_greeting = before_stripped.len() < raw_before.len();

        let raw_after = trimmed[orig_end..].trim_start_matches(is_word_boundary).trim();
        let after_stripped = strip_leading_oi(raw_after);
        let had_oi = after_stripped.len() < raw_after.len();

        if had_greeting || had_oi {
            let before = strip_leading_greeting(&before_stripped, &greetings);
            let combined = match (before.is_empty(), after_stripped.is_empty()) {
                (true, true) => String::new(),
                (true, false) => after_stripped,
                (false, true) => before,
                (false, false) => format!("{before} {after_stripped}"),
            };
            return Some(combined);
        }
    }

    None
}

pub fn build_stt_prompt(apps: &BTreeMap<String, String>, language: &str) -> String {
    let mut app_names = vec![
        "Chrome",
        "Edge",
        "Discord",
        "Spotify",
        "Visual Studio Code",
        "Notepad",
        "Calculator",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect::<Vec<_>>();
    for app in apps.keys() {
        if app_names.len() >= 20 {
            break;
        }
        if !app_names.iter().any(|t| t.eq_ignore_ascii_case(app)) {
            app_names.push(app.clone());
        }
    }
    let joined = app_names.join(", ");
    if language == "en" {
        format!(
            "Voice command for Jarvis on Windows: open {joined}, take screenshot, play pause music, next track, mute volume, check CPU, GPU, RAM, VRAM, disk status."
        )
    } else {
        format!(
            "Câu lệnh điều khiển trợ lý Jarvis trên Windows: mở {joined}, chụp ảnh màn hình, giảm âm lượng, tăng âm lượng, tắt tiếng, dừng phát nhạc, bài tiếp theo, kiểm tra CPU, GPU, RAM, VRAM, dung lượng ổ đĩa."
        )
    }
}

fn is_whisper_hallucination(text: &str) -> bool {
    let lower = text.to_lowercase();
    let patterns = [
        "ghiền mì gõ",
        "hãy subscribe",
        "subscribe cho kênh",
        "hãy đăng ký",
        "đăng ký kênh",
        "cảm ơn các bạn đã theo dõi",
        "cảm ơn các bạn đã xem",
        "cảm ơn đã xem",
        "hẹn gặp lại các bạn",
        "thank you for watching",
        "thanks for watching",
        "thank you for listening",
        "subtitles by",
        "amara.org",
        "ďakujem za pozornosť",
        "danke für's zuschauen",
        "sous-titres",
        "mbc 뉴스",
    ];
    patterns.iter().any(|p| lower.contains(p))
}

fn strip_non_speech_markers(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '♪' {
            i += 1;
            continue;
        }
        if ch == '[' || ch == '(' {
            let close = if ch == '[' { ']' } else { ')' };
            if let Some(rel) = chars[i + 1..].iter().position(|&c| c == close) {
                let inner: String = chars[i + 1..i + 1 + rel].iter().collect();
                let lower = inner.trim().to_lowercase();
                let is_non_speech = matches!(
                    lower.as_str(),
                    "blank_audio"
                        | "music"
                        | "applause"
                        | "silence"
                        | "noise"
                        | "laughter"
                        | "inhale"
                        | "exhale"
                        | "sigh"
                        | "âm nhạc"
                        | "tiếng ồn"
                        | "vỗ tay"
                        | "im lặng"
                        | "nhạc"
                        | "cười"
                        | "tiếng thở"
                ) || lower.starts_with("music ")
                    || lower.starts_with("âm nhạc ");
                if is_non_speech {
                    i += rel + 2;
                    out.push(' ');
                    continue;
                }
            }
        }
        out.push(ch);
        i += 1;
    }
    out
}

pub fn sanitize_stt_text(raw: &str) -> String {
    let stripped = strip_non_speech_markers(raw);
    let collapsed = stripped.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim();
    if trimmed.is_empty() || !trimmed.chars().any(|c| c.is_alphanumeric()) {
        return String::new();
    }
    if is_whisper_hallucination(trimmed) {
        return String::new();
    }
    trimmed.to_owned()
}

#[derive(Default)]
pub struct SentenceSplitter {
    buf: String,
}

impl SentenceSplitter {
    pub fn push(&mut self, chunk: &str) -> Vec<String> {
        self.buf.push_str(chunk);
        let mut ready = Vec::new();
        while let Some(split_idx) = find_sentence_end(&self.buf) {
            let sentence = self.buf[..split_idx].trim().to_owned();
            self.buf.drain(..split_idx);
            let cleaned = clean_for_speech(&sentence);
            if !cleaned.is_empty() {
                ready.push(cleaned);
            }
        }
        ready
    }

    pub fn finish(&mut self) -> Option<String> {
        let rem = std::mem::take(&mut self.buf);
        let cleaned = clean_for_speech(rem.trim());
        (!cleaned.is_empty()).then_some(cleaned)
    }
}

fn find_sentence_end(buf: &str) -> Option<usize> {
    if buf.contains("```") && buf.matches("```").count() % 2 == 1 {
        return None;
    }
    let mut chars = buf.char_indices().peekable();
    let mut char_count = 0usize;
    while let Some((idx, ch)) = chars.next() {
        char_count += 1;
        if ch == '\n' && char_count >= 12 {
            return Some(idx + ch.len_utf8());
        }
        if matches!(ch, '.' | '!' | '?' | '…') && char_count >= 20 {
            if let Some(&(next_idx, next_ch)) = chars.peek() {
                if next_ch.is_whitespace() {
                    return Some(next_idx + next_ch.len_utf8());
                }
            }
        }
    }
    None
}

fn decode_base64(input: &str) -> Outcome<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u8;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b' ' | b'\r' | b'\n' | b'\t' => continue,
            _ => return Err("Dữ liệu âm thanh base64 không hợp lệ.".into()),
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Ok(out)
}

#[derive(Clone, Serialize, Deserialize)]
pub struct VoicePack {
    pub whisper_server: PathBuf,
    pub stt_model: PathBuf,
    pub python_exe: Option<PathBuf>,
    pub python_paths: Vec<PathBuf>,
    pub hf_home: Option<PathBuf>,
    pub vieneu_onnx_dir: Option<PathBuf>,
    pub vieneu_codec_dir: Option<PathBuf>,
    pub piper_vi: Option<PathBuf>,
    pub piper_en: Option<PathBuf>,
}

impl VoicePack {
    pub fn is_valid(&self) -> bool {
        self.whisper_server.is_file()
            && self.stt_model.is_file()
            && fs::metadata(&self.stt_model).is_ok_and(|m| m.len() > 0)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct VoiceComponentView {
    pub id: String,
    pub group: String,
    pub name: String,
    pub subtitle: String,
    pub description: String,
    pub size_label: String,
    pub disk_bytes: Option<u64>,
    pub filename: String,
    pub installed: bool,
    pub active: bool,
    pub removable: bool,
    pub note: String,
    pub path: Option<String>,
    pub requires: Option<String>,
    pub requires_ready: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct VoicePackSummary {
    pub stt_ready: bool,
    pub stt_runtime: String,
    pub active_stt_model: String,
    pub python_onnx_ready: bool,
    pub python_tts_ready: bool,
    pub vieneu_ready: bool,
    pub piper_vi_ready: bool,
    pub piper_en_ready: bool,
    pub oww_models_ready: bool,
    pub oww_runnable: bool,
    pub imported_source: Option<String>,
    pub total_managed_bytes: u64,
}

const PREFERRED_STT_MODELS: [&str; 7] = [
    "ggml-large-v3-q8_0.bin",
    "ggml-large-v3-q5_0.bin",
    "ggml-phowhisper-large-q8_0.bin",
    "ggml-large-v3-turbo-q8_0.bin",
    "ggml-large-v3-turbo-q5_0.bin",
    "ggml-medium-q5_0.bin",
    "ggml-small-q5_1.bin",
];

fn stt_model_catalog_spec(component: &str) -> Option<(&'static str, &'static str)> {
    match component {
        "whisper_small_q5" => Some(("ggml-small-q5_1.bin", "Whisper Small Q5_1")),
        "whisper_turbo_q5" => Some(("ggml-large-v3-turbo-q5_0.bin", "Whisper Large v3 Turbo Q5_0")),
        "whisper_turbo_q8" => Some(("ggml-large-v3-turbo-q8_0.bin", "Whisper Large v3 Turbo Q8_0")),
        "whisper_large_v3_q5" => Some(("ggml-large-v3-q5_0.bin", "Whisper Large v3 Q5_0")),
        _ => None,
    }
}

pub fn stt_model_filename_for_component(component: &str) -> Option<&'static str> {
    stt_model_catalog_spec(component).map(|(fname, _)| fname)
}

fn find_nonempty_stt_in_dir(dir: &Path) -> Option<PathBuf> {
    if !dir.is_dir() {
        return None;
    }
    for name in PREFERRED_STT_MODELS {
        let p = dir.join(name);
        if p.is_file() && fs::metadata(&p).is_ok_and(|m| m.len() > 0) {
            return Some(p);
        }
    }
    let mut others = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("bin"))
                && fs::metadata(&p).is_ok_and(|m| m.len() > 0)
            {
                others.push(p);
            }
        }
    }
    others.sort();
    others.into_iter().next()
}

pub fn load_pack(root: &Path) -> Option<VoicePack> {
    let path = root.join("voice/pack.json");
    let data = fs::read(&path).ok()?;
    let mut pack: VoicePack = serde_json::from_slice(&data).ok()?;
    let mut healed = false;

    if !pack.whisper_server.is_file() {
        let fallback_exe = [
            root.join("voice/whisper_vulkan/whisper-server.exe"),
            root.join("voice/whisper/whisper-server.exe"),
        ]
        .into_iter()
        .find(|p| p.is_file());
        if let Some(exe) = fallback_exe {
            pack.whisper_server = exe;
            healed = true;
        }
    }

    if !pack.stt_model.is_file() || fs::metadata(&pack.stt_model).is_ok_and(|m| m.len() == 0) {
        let managed_models = root.join("voice/models");
        let replacement = find_nonempty_stt_in_dir(&managed_models).or_else(|| {
            pack.stt_model
                .parent()
                .filter(|dir| *dir != managed_models.as_path())
                .and_then(find_nonempty_stt_in_dir)
        });
        if let Some(model) = replacement {
            pack.stt_model = model;
            healed = true;
        }
    }

    if !pack.piper_vi.as_ref().is_some_and(|p| has_piper_model_pair(p)) {
        let standalone = root.join("voice/piper/vi_VN-vais1000-medium.onnx");
        if has_piper_model_pair(&standalone) {
            pack.piper_vi = Some(standalone);
            healed = true;
        } else if pack.piper_vi.is_some() {
            pack.piper_vi = None;
            healed = true;
        }
    }
    if !pack.piper_en.as_ref().is_some_and(|p| has_piper_model_pair(p)) {
        let standalone = root.join("voice/piper/en_US-lessac-medium.onnx");
        if has_piper_model_pair(&standalone) {
            pack.piper_en = Some(standalone);
            healed = true;
        } else if pack.piper_en.is_some() {
            pack.piper_en = None;
            healed = true;
        }
    }

    if !pack.is_valid() {
        return None;
    }
    if healed {
        let _ = crate::write_json(&path, &pack);
    }
    Some(pack)
}

fn find_first_matching(base: &Path, target_name: &str, max_depth: usize) -> Option<PathBuf> {
    if max_depth == 0 || !base.is_dir() {
        return None;
    }
    let entries = fs::read_dir(base).ok()?;
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case(target_name))
        {
            return Some(path);
        }
        if path.is_dir() {
            subdirs.push(path);
        }
    }
    for dir in subdirs {
        if let Some(found) = find_first_matching(&dir, target_name, max_depth - 1) {
            return Some(found);
        }
    }
    None
}

pub fn import_pack(root: &Path, selected: &Path) -> Outcome<VoicePack> {
    let base = if selected.join(".local").is_dir() {
        selected.join(".local")
    } else {
        selected.to_path_buf()
    };
    let whisper_server = [
        base.join("whisper/ucrt64/bin/whisper-server.exe"),
        base.join("ucrt64/bin/whisper-server.exe"),
        base.join("whisper_vulkan/whisper-server.exe"),
        base.join("whisper/whisper-server.exe"),
        base.join("whisper-server.exe"),
    ]
    .into_iter()
    .find(|p| p.is_file())
    .or_else(|| find_first_matching(&base, "whisper-server.exe", 4))
    .ok_or("Không tìm thấy whisper-server.exe trong thư mục đã chọn.")?;

    let mut stt_candidates = Vec::new();
    for name in PREFERRED_STT_MODELS {
        stt_candidates.push(base.join("models").join(name));
        stt_candidates.push(base.join(name));
    }
    let stt_model = stt_candidates
        .into_iter()
        .find(|p| p.is_file() && fs::metadata(p).is_ok_and(|m| m.len() > 0))
        .or_else(|| find_nonempty_stt_in_dir(&base.join("models")))
        .or_else(|| {
            fs::read_dir(&base)
                .ok()
                .and_then(|entries| {
                    entries
                        .flatten()
                        .map(|e| e.path())
                        .find(|p| {
                            p.is_file()
                                && p.file_name()
                                    .and_then(|n| n.to_str())
                                    .is_some_and(|n| {
                                        let l = n.to_lowercase();
                                        l.starts_with("ggml-") && l.ends_with(".bin")
                                    })
                                && fs::metadata(p).is_ok_and(|m| m.len() > 0)
                        })
                })
        })
        .ok_or("Không tìm thấy model Whisper (.bin) trong thư mục đã chọn.")?;

    let python_exe = find_first_matching(&base.join("python"), "python.exe", 3)
        .or_else(|| find_first_matching(&base, "python.exe", 2));

    let mut python_paths = Vec::new();
    for dep_dir in ["vieneu-deps", "tts-deps"] {
        let candidate = base.join(dep_dir);
        if candidate.is_dir() {
            python_paths.push(candidate);
        }
    }

    let hf_home = base.join("hf").is_dir().then(|| base.join("hf"));
    let vieneu_onnx_dir = hf_home.as_ref().and_then(|hf| {
        find_first_matching(
            &hf.join("hub/models--pnnbao-ump--VieNeu-TTS-v3-Turbo"),
            "vieneu_prefill.onnx",
            6,
        )
        .and_then(|f| f.parent().map(Path::to_path_buf))
    });
    let vieneu_codec_dir = hf_home.as_ref().and_then(|hf| {
        find_first_matching(
            &hf.join("hub/models--OpenMOSS-Team--MOSS-Audio-Tokenizer-Nano-ONNX"),
            "moss_audio_tokenizer_decode_full.onnx",
            6,
        )
        .and_then(|f| f.parent().map(Path::to_path_buf))
    });

    let piper_vi = [
        base.join("tts/vi_VN-vais1000-medium.onnx"),
        base.join("vi_VN-vais1000-medium.onnx"),
        root.join("voice/piper/vi_VN-vais1000-medium.onnx"),
    ]
    .into_iter()
    .find(|p| p.is_file());
    let piper_en = find_first_matching(&base.join("tts"), "en_US-lessac-medium.onnx", 2)
        .or_else(|| {
            let p = root.join("voice/piper/en_US-lessac-medium.onnx");
            p.is_file().then_some(p)
        });

    let voice_dir = root.join("voice");
    fs::create_dir_all(&voice_dir).map_err(|e| e.to_string())?;
    fs::write(voice_dir.join("tts_worker.py"), TTS_WORKER_SCRIPT).map_err(|e| e.to_string())?;

    let pack = VoicePack {
        whisper_server,
        stt_model,
        python_exe,
        python_paths,
        hf_home,
        vieneu_onnx_dir,
        vieneu_codec_dir,
        piper_vi,
        piper_en,
    };
    crate::write_json(&voice_dir.join("pack.json"), &pack)?;
    Ok(pack)
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub fn list_local_stt_models(root: &Path) -> Vec<String> {
    let mut dirs = vec![root.join("voice/models")];
    if let Some(pack) = load_pack(root) {
        if let Some(dir) = pack.stt_model.parent() {
            if !dirs.iter().any(|d| d == dir) {
                dirs.push(dir.to_path_buf());
            }
        }
    }
    let mut models = Vec::new();
    for dir in dirs {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() && fs::metadata(&p).is_ok_and(|m| m.len() > 0) {
                    if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                        if name.to_lowercase().ends_with(".bin")
                            && !models.iter().any(|existing: &String| existing.eq_ignore_ascii_case(name))
                        {
                            models.push(name.to_owned());
                        }
                    }
                }
            }
        }
    }
    models.sort();
    models
}

fn is_valid_oww_dir(dir: &Path) -> bool {
    dir.join("melspectrogram.onnx").is_file()
        && dir.join("embedding_model.onnx").is_file()
        && dir.join("hey_jarvis_v0.1.onnx").is_file()
}

pub fn resolve_oww_dir(root: &Path) -> Option<PathBuf> {
    let mut candidates = vec![root.join("voice/oww")];
    if let Some(pack) = load_pack(root) {
        if let Some(models_dir) = pack.stt_model.parent() {
            if let Some(local_root) = models_dir.parent() {
                candidates.push(local_root.join("wakeword"));
            }
            candidates.push(models_dir.join("wakeword"));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().take(6) {
            candidates.push(ancestor.join(".local/wakeword"));
        }
    }
    candidates.into_iter().find(|d| is_valid_oww_dir(d))
}

#[derive(Clone, Debug)]
pub struct PythonTtsRuntime {
    pub python_exe: PathBuf,
    pub python_paths: Vec<PathBuf>,
    pub hf_home: Option<PathBuf>,
    pub vieneu_onnx_dir: Option<PathBuf>,
    pub vieneu_codec_dir: Option<PathBuf>,
    pub piper_vi: Option<PathBuf>,
    pub piper_en: Option<PathBuf>,
}

impl PythonTtsRuntime {
    pub fn has_vieneu(&self) -> bool {
        self.vieneu_onnx_dir.as_ref().is_some_and(|d| d.is_dir()) && !self.python_paths.is_empty()
    }
}

fn has_nonempty_required_files(dir: &Path, specs: &[(&str, u64)]) -> bool {
    dir.is_dir()
        && specs.iter().all(|(fname, _)| {
            let p = dir.join(fname);
            p.is_file() && fs::metadata(&p).is_ok_and(|m| m.len() > 0)
        })
}

fn dir_has_onnx_and_numpy(dir: &Path) -> bool {
    dir.join("onnxruntime").is_dir() && dir.join("numpy").is_dir()
}

pub fn managed_python_onnx_runtime(root: &Path) -> Option<(PathBuf, Vec<PathBuf>)> {
    let voice_dir = root.join("voice");
    let python_exe = find_first_matching(&voice_dir.join("python"), "python.exe", 3)?;
    let mut paths = Vec::new();
    let mut has_deps = false;
    for dep in ["py-deps", "vieneu-deps", "tts-deps"] {
        let p = voice_dir.join(dep);
        if p.is_dir() {
            if dir_has_onnx_and_numpy(&p) {
                has_deps = true;
            }
            paths.push(p);
        }
    }
    has_deps.then_some((python_exe, paths))
}

pub fn is_managed_python_onnx_ready(root: &Path) -> bool {
    managed_python_onnx_runtime(root).is_some()
}

pub fn managed_python_onnx_bytes(root: &Path) -> u64 {
    let voice_dir = root.join("voice");
    dir_size_bytes(&voice_dir.join("python"))
        .saturating_add(dir_size_bytes(&voice_dir.join("py-deps")))
        .saturating_add(dir_size_bytes(&voice_dir.join("tools")))
}

pub fn has_python_onnx_runtime(root: &Path) -> bool {
    resolve_oww_python(root).is_some()
}

pub fn managed_vieneu_runtime(root: &Path) -> Option<PythonTtsRuntime> {
    let voice_dir = root.join("voice");
    let (python_exe, base_paths) = resolve_oww_python(root)?;
    let deps_dir = voice_dir.join("vieneu-deps");
    if !deps_dir.join("vieneu").is_dir() {
        return None;
    }
    let onnx_dir = voice_dir.join("vieneu/onnx_int8");
    if !has_nonempty_required_files(&onnx_dir, &VIENEU_ONNX_FILES) {
        return None;
    }
    let codec_dir = voice_dir.join("vieneu/codec");
    if !has_nonempty_required_files(&codec_dir, &MOSS_CODEC_FILES) {
        return None;
    }
    let mut python_paths = vec![deps_dir];
    for p in base_paths {
        if !python_paths.contains(&p) {
            python_paths.push(p);
        }
    }
    Some(PythonTtsRuntime {
        python_exe,
        python_paths,
        hf_home: None,
        vieneu_onnx_dir: Some(onnx_dir),
        vieneu_codec_dir: Some(codec_dir),
        piper_vi: find_piper_standalone_model(root, "vi"),
        piper_en: find_piper_standalone_model(root, "en"),
    })
}

pub fn is_managed_vieneu_ready(root: &Path) -> bool {
    managed_vieneu_runtime(root).is_some()
}

pub fn managed_vieneu_bytes(root: &Path) -> u64 {
    let voice_dir = root.join("voice");
    dir_size_bytes(&voice_dir.join("vieneu")).saturating_add(dir_size_bytes(&voice_dir.join("vieneu-deps")))
}

pub fn discover_vieneu_runtime(root: &Path) -> Option<PythonTtsRuntime> {
    if let Some(managed) = managed_vieneu_runtime(root) {
        return Some(managed);
    }

    if let Some(pack) = load_pack(root) {
        if let Some(py) = pack.python_exe.filter(|p| p.is_file()) {
            let has_vieneu = pack
                .vieneu_onnx_dir
                .as_ref()
                .is_some_and(|d| d.is_dir())
                && !pack.python_paths.is_empty();
            if has_vieneu || pack.piper_vi.is_some() || pack.piper_en.is_some() {
                return Some(PythonTtsRuntime {
                    python_exe: py,
                    python_paths: pack.python_paths,
                    hf_home: pack.hf_home,
                    vieneu_onnx_dir: pack.vieneu_onnx_dir,
                    vieneu_codec_dir: pack.vieneu_codec_dir,
                    piper_vi: pack.piper_vi.or_else(|| find_piper_standalone_model(root, "vi")),
                    piper_en: pack.piper_en.or_else(|| find_piper_standalone_model(root, "en")),
                });
            }
        }
    }

    #[cfg(not(test))]
    {
        let mut bases = vec![root.join("voice")];
        if let Ok(cwd) = std::env::current_dir() {
            bases.push(cwd.join(".local"));
            if let Some(parent) = cwd.parent() {
                bases.push(parent.join(".local"));
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            for ancestor in exe.ancestors().take(6) {
                bases.push(ancestor.join(".local"));
            }
        }
        for base in bases {
            let Some(python_exe) = find_first_matching(&base.join("python"), "python.exe", 3) else {
                continue;
            };
            let mut python_paths = Vec::new();
            for dep in ["vieneu-deps", "tts-deps"] {
                let candidate = base.join(dep);
                if candidate.is_dir() {
                    python_paths.push(candidate);
                }
            }
            if python_paths.is_empty() {
                continue;
            }
            let hf_home = base.join("hf").is_dir().then(|| base.join("hf"));
            let vieneu_onnx_dir = hf_home.as_ref().and_then(|hf| {
                find_first_matching(
                    &hf.join("hub/models--pnnbao-ump--VieNeu-TTS-v3-Turbo"),
                    "vieneu_prefill.onnx",
                    6,
                )
                .and_then(|f| f.parent().map(Path::to_path_buf))
            });
            let vieneu_codec_dir = hf_home.as_ref().and_then(|hf| {
                find_first_matching(
                    &hf.join("hub/models--OpenMOSS-Team--MOSS-Audio-Tokenizer-Nano-ONNX"),
                    "moss_audio_tokenizer_decode_full.onnx",
                    6,
                )
                .and_then(|f| f.parent().map(Path::to_path_buf))
            });
            if vieneu_onnx_dir.is_some() {
                return Some(PythonTtsRuntime {
                    python_exe,
                    python_paths,
                    hf_home,
                    vieneu_onnx_dir,
                    vieneu_codec_dir,
                    piper_vi: find_piper_standalone_model(root, "vi"),
                    piper_en: find_piper_standalone_model(root, "en"),
                });
            }
        }
    }

    None
}

pub fn resolve_oww_python(root: &Path) -> Option<(PathBuf, Vec<PathBuf>)> {
    if let Some(managed) = managed_python_onnx_runtime(root) {
        return Some(managed);
    }
    if let Some(pack) = load_pack(root) {
        let managed_py_dir = root.join("voice/python");
        if let Some(py) = pack
            .python_exe
            .filter(|p| p.is_file() && !p.starts_with(&managed_py_dir))
        {
            return Some((py, pack.python_paths));
        }
    }
    #[cfg(not(test))]
    {
        let mut bases = Vec::new();
        if let Ok(cwd) = std::env::current_dir() {
            bases.push(cwd.join(".local"));
            if let Some(parent) = cwd.parent() {
                bases.push(parent.join(".local"));
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            for ancestor in exe.ancestors().take(6) {
                bases.push(ancestor.join(".local"));
            }
        }
        for base in bases {
            if let Some(py_exe) = find_first_matching(&base.join("python"), "python.exe", 3) {
                let mut paths = Vec::new();
                for dep in ["vieneu-deps", "tts-deps"] {
                    let p = base.join(dep);
                    if p.is_dir() {
                        paths.push(p);
                    }
                }
                if !paths.is_empty() {
                    return Some((py_exe, paths));
                }
            }
        }
    }
    None
}

pub fn is_oww_runnable(root: &Path) -> bool {
    resolve_oww_dir(root).is_some() && resolve_oww_python(root).is_some()
}

pub fn dir_size_bytes(path: &Path) -> u64 {
    let Ok(meta) = fs::metadata(path) else {
        return 0;
    };
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    let mut total = 0u64;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            total = total.saturating_add(dir_size_bytes(&entry.path()));
        }
    }
    total
}

fn resolve_model_file_on_disk(root: &Path, pack: Option<&VoicePack>, filename: &str) -> Option<PathBuf> {
    let managed = root.join("voice/models").join(filename);
    if managed.is_file() && fs::metadata(&managed).is_ok_and(|m| m.len() > 0) {
        return Some(managed);
    }
    if let Some(dir) = pack.and_then(|p| p.stt_model.parent()) {
        let p = dir.join(filename);
        if p.is_file() && fs::metadata(&p).is_ok_and(|m| m.len() > 0) {
            return Some(p);
        }
    }
    None
}

fn resolve_active_stt_model_name(root: &Path, pack: Option<&VoicePack>, settings: &VoiceSettings) -> String {
    let Some(p) = pack else {
        return String::new();
    };
    let force_cpu = settings.stt_backend == "cpu"
        || (settings.stt_backend != "vulkan" && !is_whisper_vulkan_ready(root));
    let chosen = VoiceEngine::resolve_local_model_path(root, p, force_cpu, &settings.stt_local_model);
    chosen
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_owned()
}

pub fn voice_pack_summary(root: &Path, settings: &VoiceSettings) -> VoicePackSummary {
    let pack = load_pack(root);
    let stt_ready = pack.is_some();
    let vulkan_ready = is_whisper_vulkan_ready(root);
    let stt_runtime = if !stt_ready {
        if vulkan_ready { "vulkan" } else { "none" }
    } else if vulkan_ready {
        "vulkan"
    } else {
        "cpu"
    }
    .to_owned();
    let active_stt_model = resolve_active_stt_model_name(root, pack.as_ref(), settings);
    let piper = piper_standalone_status(root);
    let py_rt = discover_vieneu_runtime(root);
    let python_onnx_ready = has_python_onnx_runtime(root);
    let python_tts_ready = python_onnx_ready
        || py_rt.is_some()
        || pack
            .as_ref()
            .is_some_and(|p| p.python_exe.as_ref().is_some_and(|e| e.is_file()));
    let vieneu_ready = py_rt.as_ref().is_some_and(PythonTtsRuntime::has_vieneu);
    let oww_models_ready = resolve_oww_dir(root).is_some();
    let oww_runnable = oww_models_ready && python_onnx_ready;
    let managed_voice_dir = root.join("voice");
    let imported_source = pack.as_ref().and_then(|p| {
        if p.whisper_server.starts_with(&managed_voice_dir)
            && p.stt_model.starts_with(&managed_voice_dir)
        {
            None
        } else {
            p.stt_model
                .parent()
                .and_then(Path::parent)
                .or_else(|| p.stt_model.parent())
                .map(|d| d.to_string_lossy().into_owned())
        }
    });
    let total_managed_bytes = dir_size_bytes(&managed_voice_dir);

    VoicePackSummary {
        stt_ready,
        stt_runtime,
        active_stt_model,
        python_onnx_ready,
        python_tts_ready,
        vieneu_ready,
        piper_vi_ready: piper.has_vi,
        piper_en_ready: piper.has_en,
        oww_models_ready,
        oww_runnable,
        imported_source,
        total_managed_bytes,
    }
}

pub fn voice_components(root: &Path, settings: &VoiceSettings) -> Vec<VoiceComponentView> {
    let pack = load_pack(root);
    let managed_voice = root.join("voice");
    let active_model_name = resolve_active_stt_model_name(root, pack.as_ref(), settings);
    let vulkan_installed = is_whisper_vulkan_ready(root);
    let vk_managed_dir = managed_voice.join("whisper_vulkan");
    let vk_bytes = vk_managed_dir.is_dir().then(|| dir_size_bytes(&vk_managed_dir));
    let vk_active = vulkan_installed && settings.stt_backend != "cpu";

    let vk_path = if vk_managed_dir.is_dir() {
        Some(crate::resources::clean_display_path(&vk_managed_dir))
    } else {
        vulkan_installed
            .then(|| pack.as_ref().map(|p| crate::resources::clean_display_path(&p.whisper_server)))
            .flatten()
    };

    let py_rt = discover_vieneu_runtime(root);
    let vieneu_installed = py_rt.as_ref().is_some_and(PythonTtsRuntime::has_vieneu);
    let py_onnx_info = resolve_oww_python(root);
    let py_onnx_ready = py_onnx_info.is_some();
    let py_onnx_managed = is_managed_python_onnx_ready(root);
    let oww_dir = resolve_oww_dir(root);
    let oww_runnable = oww_dir.is_some() && py_onnx_ready;

    let mut out = Vec::with_capacity(9);
    out.push(VoiceComponentView {
        id: "whisper_vulkan_gpu".into(),
        group: "stt_runtime".into(),
        name: "Whisper Runtime GPU Vulkan".into(),
        subtitle: "Tăng tốc NVIDIA / AMD / Intel".into(),
        description: "Thay runtime CPU mặc định bằng bản hỗ trợ GPU Vulkan (tự dự phòng CPU nếu thiếu VRAM).".into(),
        size_label: "~28 MB".into(),
        disk_bytes: vk_bytes,
        filename: "whisper-server.exe".into(),
        installed: vulkan_installed,
        active: vk_active,
        removable: vk_managed_dir.is_dir(),
        note: if vulkan_installed && !vk_managed_dir.is_dir() {
            "Đang dùng từ thư mục gói cục bộ".into()
        } else {
            String::new()
        },
        path: vk_path,
        requires: None,
        requires_ready: true,
    });
    out.push(VoiceComponentView {
        id: "python_onnx_runtime".into(),
        group: "stt_runtime".into(),
        name: "Python 3.12 + ONNX Runtime".into(),
        subtitle: "Nền tảng dùng chung cho VieNeu-TTS & openWakeWord".into(),
        description: "Môi trường Python 3.12 thu gọn kèm onnxruntime và numpy cài độc lập trong thư mục Jarvis. Cần tải gói này trước khi cài VieNeu-TTS hoặc openWakeWord.".into(),
        size_label: "~55 MB".into(),
        disk_bytes: if py_onnx_managed {
            Some(managed_python_onnx_bytes(root))
        } else {
            None
        },
        filename: "python.exe".into(),
        installed: py_onnx_ready,
        active: py_onnx_ready && (vieneu_installed || oww_dir.is_some()),
        removable: py_onnx_managed,
        note: if py_onnx_ready && !py_onnx_managed {
            "Đang dùng từ thư mục gói cục bộ ngoài".into()
        } else {
            String::new()
        },
        path: if py_onnx_managed {
            Some(crate::resources::clean_display_path(&managed_voice.join("python")))
        } else {
            py_onnx_info.as_ref().map(|(p, _)| crate::resources::clean_display_path(p))
        },
        requires: None,
        requires_ready: true,
    });

    let stt_specs = [
        (
            "whisper_small_q5",
            "ggml-small-q5_1.bin",
            "Whisper Small Q5_1",
            "Nhẹ & nhanh cho mọi máy · CPU tốt",
            "Phù hợp máy văn phòng, chế độ Tiết kiệm VRAM hoặc CPU thuần.",
            "~190 MB",
        ),
        (
            "whisper_turbo_q5",
            "ggml-large-v3-turbo-q5_0.bin",
            "Whisper Large v3 Turbo Q5_0",
            "Cân bằng tốc độ & độ chính xác",
            "Đa số máy dùng hàng ngày: nhận diện tiếng Việt–Anh nhanh và ổn định.",
            "~574 MB",
        ),
        (
            "whisper_turbo_q8",
            "ggml-large-v3-turbo-q8_0.bin",
            "Whisper Large v3 Turbo Q8_0",
            "Nhanh & nét · Ít sai dấu tiếng Việt",
            "Chất lượng gần tương đương Large v3 nhưng phản hồi nhanh hơn đáng kể trên GPU.",
            "~874 MB",
        ),
        (
            "whisper_large_v3_q5",
            "ggml-large-v3-q5_0.bin",
            "Whisper Large v3 Q5_0",
            "Chuẩn song ngữ Việt–Anh nhất",
            "Độ chính xác cao nhất cho câu dài, thuật ngữ kỹ thuật Anh–Việt (khuyên dùng GPU).",
            "~1,08 GB",
        ),
    ];
    for (id, fname, name, subtitle, desc, size_label) in stt_specs {
        let on_disk = resolve_model_file_on_disk(root, pack.as_ref(), fname);
        let disk_bytes = on_disk.as_ref().and_then(|p| fs::metadata(p).ok().map(|m| m.len()));
        let managed_file = managed_voice.join("models").join(fname);
        let in_managed = managed_file.is_file();
        let active = on_disk.is_some() && active_model_name.eq_ignore_ascii_case(fname);
        out.push(VoiceComponentView {
            id: id.into(),
            group: "stt_model".into(),
            name: name.into(),
            subtitle: subtitle.into(),
            description: desc.into(),
            size_label: size_label.into(),
            disk_bytes,
            filename: fname.into(),
            installed: on_disk.is_some(),
            active,
            removable: in_managed,
            note: if on_disk.is_some() && !in_managed {
                "Từ gói cục bộ (chỉ gỡ ở thư mục nguồn)".into()
            } else {
                String::new()
            },
            path: on_disk
                .as_ref()
                .map(|p| crate::resources::clean_display_path(p)),
            requires: None,
            requires_ready: true,
        });
    }

    let piper_dir = managed_voice.join("piper");
    let vieneu_managed = is_managed_vieneu_ready(root);
    let vieneu_active = vieneu_installed
        && settings.voice_vi != "Piper (Nhẹ)"
        && matches!(settings.tts_provider.as_str(), "auto" | "local_python");
    let vieneu_dir = py_rt.as_ref().and_then(|rt| rt.vieneu_onnx_dir.as_ref());
    out.push(VoiceComponentView {
        id: "vieneu_python".into(),
        group: "tts".into(),
        name: "VieNeu-TTS v3 Turbo (5 giọng Việt)".into(),
        subtitle: "Hải Đăng, Thiện Minh (Nam) · Trúc Ly, Mai Anh, Thùy Dung (Nữ)".into(),
        description: "Bộ tổng hợp giọng nói tiếng Việt đa giọng đọc (Nam/Nữ), chạy hoàn toàn trên máy."
            .into(),
        size_label: "~225 MB".into(),
        disk_bytes: if vieneu_managed {
            Some(managed_vieneu_bytes(root))
        } else if vieneu_installed {
            vieneu_dir.map(|d| dir_size_bytes(d))
        } else {
            None
        },
        filename: "vieneu_prefill.onnx".into(),
        installed: vieneu_installed,
        active: vieneu_active,
        removable: vieneu_managed,
        note: if vieneu_installed && !vieneu_managed {
            "Đang dùng từ thư mục cục bộ ngoài (chỉ gỡ ở thư mục nguồn)".into()
        } else if !vieneu_installed && !py_onnx_ready {
            "Yêu cầu tải & cài “Python 3.12 + ONNX Runtime” ở mục 1 trước.".into()
        } else if !vieneu_installed {
            "Đã sẵn sàng Python ONNX — bấm “Tải & Cài” để tải model VieNeu (~225 MB).".into()
        } else {
            String::new()
        },
        path: if vieneu_managed {
            Some(crate::resources::clean_display_path(
                &managed_voice.join("vieneu"),
            ))
        } else if vieneu_installed {
            vieneu_dir.map(|d| crate::resources::clean_display_path(d))
        } else {
            None
        },
        requires: Some("python_onnx_runtime".into()),
        requires_ready: py_onnx_ready,
    });

    let piper_vi_path = find_piper_standalone_model(root, "vi");
    let piper_vi_installed = piper_vi_path.is_some();
    let piper_vi_managed = has_piper_model_pair(&piper_dir.join("vi_VN-vais1000-medium.onnx"));
    let piper_vi_bytes = if piper_vi_managed {
        Some(
            fs::metadata(piper_dir.join("vi_VN-vais1000-medium.onnx"))
                .map(|m| m.len())
                .unwrap_or(0),
        )
    } else {
        None
    };
    out.push(VoiceComponentView {
        id: "piper_vi_standalone".into(),
        group: "tts".into(),
        name: "Giọng Việt Piper Standalone".into(),
        subtitle: "vi_VN-vais1000-medium (Giọng nữ) · Offline 100%".into(),
        description: "Chạy độc lập bằng piper.exe trên mọi máy Windows sạch, không cần cài Python.".into(),
        size_label: "~75 MB".into(),
        disk_bytes: piper_vi_bytes,
        filename: "vi_VN-vais1000-medium.onnx".into(),
        installed: piper_vi_installed,
        active: piper_vi_installed
            && (settings.tts_provider == "piper_standalone"
                || (settings.tts_provider == "auto"
                    && (!vieneu_installed || settings.voice_vi == "Piper (Nhẹ)"))),
        removable: piper_vi_managed,
        note: if piper_vi_installed && !piper_vi_managed {
            "Đang dùng từ gói cục bộ".into()
        } else {
            String::new()
        },
        path: piper_vi_path
            .as_ref()
            .map(|p| crate::resources::clean_display_path(p)),
        requires: None,
        requires_ready: true,
    });

    let piper_en_path = find_piper_standalone_model(root, "en");
    let piper_en_installed = piper_en_path.is_some();
    let piper_en_managed = has_piper_model_pair(&piper_dir.join("en_US-lessac-medium.onnx"));
    let piper_en_bytes = if piper_en_managed {
        Some(
            fs::metadata(piper_dir.join("en_US-lessac-medium.onnx"))
                .map(|m| m.len())
                .unwrap_or(0),
        )
    } else {
        None
    };
    out.push(VoiceComponentView {
        id: "piper_en_standalone".into(),
        group: "tts".into(),
        name: "Giọng Anh Piper Standalone".into(),
        subtitle: "en_US-lessac-medium · Offline 100%".into(),
        description: "Giọng đọc tiếng Anh tự nhiên không cần Python (chọn “Piper English” ở mục Giọng tiếng Anh).".into(),
        size_label: "~65 MB".into(),
        disk_bytes: piper_en_bytes,
        filename: "en_US-lessac-medium.onnx".into(),
        installed: piper_en_installed,
        active: piper_en_installed && settings.voice_en == "Piper English",
        removable: piper_en_managed,
        note: if piper_en_installed && !piper_en_managed {
            "Đang dùng từ gói cục bộ".into()
        } else {
            String::new()
        },
        path: piper_en_path
            .as_ref()
            .map(|p| crate::resources::clean_display_path(p)),
        requires: None,
        requires_ready: true,
    });

    let oww_managed = is_valid_oww_dir(&managed_voice.join("oww"));
    let oww_bytes = oww_managed.then(|| dir_size_bytes(&managed_voice.join("oww")));
    out.push(VoiceComponentView {
        id: "openwakeword".into(),
        group: "wake".into(),
        name: "openWakeWord ONNX (Hey Jarvis)".into(),
        subtitle: if oww_runnable {
            "Sẵn sàng (<80ms · CPU <1%)".into()
        } else if oww_dir.is_some() {
            "Thiếu Python onnxruntime — tự dùng Whisper".into()
        } else {
            "Nhẹ · Yêu cầu Python onnxruntime".into()
        },
        description: "3 mô hình ONNX nhận diện “Hey Jarvis” siêu nhẹ. Nếu chưa có Python runtime, Jarvis tự dùng Whisper thay thế.".into(),
        size_label: "~3,6 MB".into(),
        disk_bytes: oww_bytes,
        filename: "hey_jarvis_v0.1.onnx".into(),
        installed: oww_dir.is_some(),
        active: settings.wake_word && oww_runnable && settings.wake_engine != "whisper",
        removable: oww_managed,
        note: if oww_dir.is_some() && !oww_runnable {
            "Đã có 3 tệp ONNX nhưng chưa cài “Python 3.12 + ONNX Runtime” ở mục 1 — chế độ Tự động tạm dùng Whisper.".into()
        } else if oww_dir.is_none() && !py_onnx_ready {
            "Yêu cầu tải & cài “Python 3.12 + ONNX Runtime” ở mục 1 trước.".into()
        } else {
            String::new()
        },
        path: oww_dir
            .as_ref()
            .map(|p| crate::resources::clean_display_path(p)),
        requires: Some("python_onnx_runtime".into()),
        requires_ready: py_onnx_ready,
    });

    out
}

pub fn remove_component(root: &Path, component: &str) -> Outcome<String> {
    let voice_dir = root.join("voice");
    let pack_path = voice_dir.join("pack.json");
    let mut existing_pack = fs::read(&pack_path)
        .ok()
        .and_then(|d| serde_json::from_slice::<VoicePack>(&d).ok());

    if component == "whisper_vulkan_gpu" {
        let vk_dir = voice_dir.join("whisper_vulkan");
        if vk_dir.is_dir() {
            fs::remove_dir_all(&vk_dir).map_err(|e| e.to_string())?;
        }
        if let Some(ref mut pack) = existing_pack {
            if pack.whisper_server.starts_with(&vk_dir) {
                let cpu_exe = voice_dir.join("whisper/whisper-server.exe");
                if cpu_exe.is_file() {
                    pack.whisper_server = cpu_exe;
                    crate::write_json(&pack_path, pack)?;
                } else {
                    let _ = fs::remove_file(&pack_path);
                }
            }
        }
        return Ok("Đã gỡ runtime Whisper GPU Vulkan.".into());
    }

    if component == "whisper_cpu_runtime" {
        let cpu_dir = voice_dir.join("whisper");
        if cpu_dir.is_dir() {
            fs::remove_dir_all(&cpu_dir).map_err(|e| e.to_string())?;
        }
        if let Some(ref mut pack) = existing_pack {
            if pack.whisper_server.starts_with(&cpu_dir) {
                let vk_exe = voice_dir.join("whisper_vulkan/whisper-server.exe");
                if vk_exe.is_file() {
                    pack.whisper_server = vk_exe;
                    crate::write_json(&pack_path, pack)?;
                } else {
                    let _ = fs::remove_file(&pack_path);
                }
            }
        }
        return Ok("Đã gỡ runtime Whisper CPU.".into());
    }

    if component == "piper_runtime" {
        let piper_dir = voice_dir.join("piper");
        if piper_dir.is_dir() {
            fs::remove_dir_all(&piper_dir).map_err(|e| e.to_string())?;
        }
        if let Some(ref mut pack) = existing_pack {
            let mut changed = false;
            if pack.piper_vi.as_ref().is_some_and(|p| p.starts_with(&piper_dir)) {
                pack.piper_vi = None;
                changed = true;
            }
            if pack.piper_en.as_ref().is_some_and(|p| p.starts_with(&piper_dir)) {
                pack.piper_en = None;
                changed = true;
            }
            if changed {
                let _ = crate::write_json(&pack_path, pack);
            }
        }
        return Ok("Đã gỡ runtime Piper Standalone và các giọng Piper đi kèm.".into());
    }

    if component == "openwakeword" {
        let oww_dir = voice_dir.join("oww");
        if oww_dir.is_dir() {
            fs::remove_dir_all(&oww_dir).map_err(|e| e.to_string())?;
        }
        return Ok("Đã gỡ bộ mô hình openWakeWord ONNX.".into());
    }

    if component == "python_onnx_runtime" {
        let py_dir = voice_dir.join("python");
        let py_deps = voice_dir.join("py-deps");
        for sub in ["python", "py-deps", "tools", ".uv-cache", "uv-win-x64.zip"] {
            let p = voice_dir.join(sub);
            if p.is_dir() {
                fs::remove_dir_all(&p).map_err(|e| e.to_string())?;
            } else if p.is_file() {
                let _ = fs::remove_file(&p);
            }
        }
        if let Some(ref mut pack) = existing_pack {
            let mut changed = false;
            if pack.python_exe.as_ref().is_some_and(|p| p.starts_with(&py_dir)) {
                pack.python_exe = None;
                changed = true;
            }
            let prev_len = pack.python_paths.len();
            pack.python_paths.retain(|p| !p.starts_with(&py_deps));
            if pack.python_paths.len() != prev_len {
                changed = true;
            }
            if changed {
                let _ = crate::write_json(&pack_path, pack);
            }
        }
        return Ok("Đã gỡ môi trường Python 3.12 + ONNX Runtime.".into());
    }

    if component == "vieneu_python" {
        let deps_dir = voice_dir.join("vieneu-deps");
        for sub in ["vieneu", "vieneu-deps"] {
            let p = voice_dir.join(sub);
            if p.is_dir() {
                fs::remove_dir_all(&p).map_err(|e| e.to_string())?;
            }
        }
        if let Some(ref mut pack) = existing_pack {
            let mut changed = false;
            if pack
                .vieneu_onnx_dir
                .as_ref()
                .is_some_and(|p| p.starts_with(&voice_dir))
            {
                pack.vieneu_onnx_dir = None;
                changed = true;
            }
            if pack
                .vieneu_codec_dir
                .as_ref()
                .is_some_and(|p| p.starts_with(&voice_dir))
            {
                pack.vieneu_codec_dir = None;
                changed = true;
            }
            let prev_len = pack.python_paths.len();
            pack.python_paths.retain(|p| !p.starts_with(&deps_dir));
            if pack.python_paths.len() != prev_len {
                changed = true;
            }
            if changed {
                let _ = crate::write_json(&pack_path, pack);
            }
        }
        return Ok("Đã gỡ gói giọng đọc VieNeu-TTS v3 Turbo (giữ nguyên Python 3.12 + ONNX Runtime).".into());
    }

    if component == "piper_vi_standalone" || component == "piper_en_standalone" {
        let piper_dir = voice_dir.join("piper");
        let stem = if component == "piper_en_standalone" {
            "en_US-lessac-medium.onnx"
        } else {
            "vi_VN-vais1000-medium.onnx"
        };
        let _ = fs::remove_file(piper_dir.join(stem));
        let _ = fs::remove_file(piper_dir.join(format!("{stem}.json")));
        if let Some(ref mut pack) = existing_pack {
            if component == "piper_en_standalone" {
                pack.piper_en = None;
            } else {
                pack.piper_vi = None;
            }
            let _ = crate::write_json(&pack_path, pack);
        }
        let has_any_piper = has_piper_model_pair(&piper_dir.join("vi_VN-vais1000-medium.onnx"))
            || has_piper_model_pair(&piper_dir.join("en_US-lessac-medium.onnx"));
        if !has_any_piper && piper_dir.is_dir() {
            let _ = fs::remove_dir_all(&piper_dir);
        }
        return Ok(if component == "piper_en_standalone" {
            "Đã gỡ giọng tiếng Anh Piper Standalone.".into()
        } else {
            "Đã gỡ giọng tiếng Việt Piper Standalone.".into()
        });
    }

    let (fname, label) = if let Some((f, l)) = stt_model_catalog_spec(component) {
        (f.to_owned(), l.to_owned())
    } else if component.ends_with(".bin")
        && !component.contains('/')
        && !component.contains('\\')
        && !component.contains("..")
    {
        (component.to_owned(), component.to_owned())
    } else {
        return Err("Thành phần giọng nói không hợp lệ.".into());
    };

    let models_dir = voice_dir.join("models");
    let target = models_dir.join(&fname);
    if !target.is_file() {
        return Err("Model này nằm ở thư mục ngoài hoặc chưa được tải về thư mục Jarvis.".into());
    }
    fs::remove_file(&target).map_err(|e| e.to_string())?;

    if let Some(ref mut pack) = existing_pack {
        if pack.stt_model == target || !pack.stt_model.is_file() {
            let next = find_nonempty_stt_in_dir(&models_dir).or_else(|| {
                pack.stt_model
                    .parent()
                    .filter(|d| *d != models_dir.as_path())
                    .and_then(find_nonempty_stt_in_dir)
            });
            if let Some(replacement) = next {
                pack.stt_model = replacement;
                crate::write_json(&pack_path, pack)?;
            } else {
                let _ = fs::remove_file(&pack_path);
            }
        }
    }

    Ok(format!("Đã gỡ model {label} ({fname})."))
}

struct WhisperDaemon {
    child: Child,
    port: u16,
    effective_cpu: bool,
    model_path: PathBuf,
}

impl Drop for WhisperDaemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct OwwDaemon {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Drop for OwwDaemon {
    fn drop(&mut self) {
        let _ = writeln!(self.stdin, r#"{{"cmd":"quit"}}"#);
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct TtsDaemon {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
}

impl Drop for TtsDaemon {
    fn drop(&mut self) {
        let _ = writeln!(self.stdin, r#"{{"id":0,"cmd":"quit"}}"#);
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct VoiceEngine {
    whisper: Mutex<Option<WhisperDaemon>>,
    tts: Mutex<Option<TtsDaemon>>,
    oww: Mutex<Option<OwwDaemon>>,
    last_used_ms: AtomicU64,
    gpu_fallback_active: AtomicBool,
    pub playback: Arc<PlaybackManager>,
    pub recording_active: AtomicBool,
    pub stop_recording_flag: AtomicBool,
    pub cancel_recording_flag: AtomicBool,
    pub wake_restart_flag: AtomicBool,
    pub gate: tokio::sync::Mutex<()>,
}

impl Default for VoiceEngine {
    fn default() -> Self {
        Self {
            whisper: Mutex::new(None),
            tts: Mutex::new(None),
            oww: Mutex::new(None),
            last_used_ms: AtomicU64::new(0),
            gpu_fallback_active: AtomicBool::new(false),
            playback: Arc::new(PlaybackManager::default()),
            recording_active: AtomicBool::new(false),
            stop_recording_flag: AtomicBool::new(false),
            cancel_recording_flag: AtomicBool::new(false),
            wake_restart_flag: AtomicBool::new(false),
            gate: tokio::sync::Mutex::new(()),
        }
    }
}

impl VoiceEngine {
    fn touch(&self) {
        self.last_used_ms.store(now_epoch_ms(), Ordering::SeqCst);
    }

    pub fn stop_daemons(&self) {
        self.gpu_fallback_active.store(false, Ordering::SeqCst);
        let _ = self.whisper.lock().unwrap().take();
        let _ = self.tts.lock().unwrap().take();
        let _ = self.oww.lock().unwrap().take();
    }

    pub fn stop_all(&self) {
        self.cancel_recording_flag.store(true, Ordering::SeqCst);
        self.stop_recording_flag.store(true, Ordering::SeqCst);
        self.playback.stop();
        self.stop_daemons();
    }

    pub fn reap_if_idle(&self, timeout_secs: u32, keep_whisper_warm: bool) {
        if timeout_secs == 0 {
            return;
        }
        let last = self.last_used_ms.load(Ordering::SeqCst);
        if last == 0
            || self.recording_active.load(Ordering::SeqCst)
            || self.playback.is_actively_speaking()
        {
            return;
        }
        if now_epoch_ms().saturating_sub(last) >= u64::from(timeout_secs) * 1_000 {
            if !keep_whisper_warm {
                let _ = self.whisper.lock().unwrap().take();
            }
            let _ = self.tts.lock().unwrap().take();
            if !keep_whisper_warm {
                self.last_used_ms.store(0, Ordering::SeqCst);
            }
        }
    }

    pub fn warmup_whisper(&self, root: &Path, backend: &str, local_model: &str) {
        if let Some(pack) = load_pack(root) {
            let _ = self.ensure_whisper(root, &pack, backend, local_model);
        }
    }

    fn resolve_local_model_path(
        root: &Path,
        pack: &VoicePack,
        force_cpu: bool,
        requested: &str,
    ) -> PathBuf {
        let requested = requested.trim();
        let managed_models = root.join("voice/models");
        let find_model = |fname: &str| -> Option<PathBuf> {
            let p1 = managed_models.join(fname);
            if p1.is_file() && fs::metadata(&p1).is_ok_and(|m| m.len() > 0) {
                return Some(p1);
            }
            if let Some(dir) = pack.stt_model.parent() {
                let p2 = dir.join(fname);
                if p2.is_file() && fs::metadata(&p2).is_ok_and(|m| m.len() > 0) {
                    return Some(p2);
                }
            }
            None
        };

        if !requested.is_empty() {
            if let Some(found) = find_model(requested) {
                return found;
            }
        }
        if force_cpu {
            if let Some(small) = find_model("ggml-small-q5_1.bin") {
                return small;
            }
        } else {
            for preferred in PREFERRED_STT_MODELS {
                if let Some(found) = find_model(preferred) {
                    return found;
                }
            }
        }
        pack.stt_model.clone()
    }

    fn ensure_whisper(
        &self,
        root: &Path,
        pack: &VoicePack,
        backend: &str,
        local_model: &str,
    ) -> Outcome<u16> {
        self.touch();
        let vulkan_ready = is_whisper_vulkan_ready(root);
        let effective_cpu = backend == "cpu"
            || (backend != "vulkan"
                && (self.gpu_fallback_active.load(Ordering::SeqCst) || !vulkan_ready));
        let wanted_model = Self::resolve_local_model_path(root, pack, effective_cpu, local_model);
        let mut guard = self.whisper.lock().unwrap();
        if let Some(daemon) = guard.as_mut() {
            if matches!(daemon.child.try_wait(), Ok(None))
                && daemon.effective_cpu == effective_cpu
                && daemon.model_path == wanted_model
            {
                return Ok(daemon.port);
            }
            let _ = guard.take();
        }

        let threads = std::thread::available_parallelism()
            .map(|n| n.get().clamp(2, 8))
            .unwrap_or(4)
            .to_string();
        let log_path = root.join("voice/whisper-server.log");

        let try_spawn = |force_cpu: bool| -> Outcome<WhisperDaemon> {
            let listener =
                std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
            let port = listener.local_addr().map_err(|e| e.to_string())?.port();
            drop(listener);

            let mut cmd = Command::new(&pack.whisper_server);
            if let Some(bin_dir) = pack.whisper_server.parent() {
                cmd.current_dir(bin_dir);
            }
            let chosen_model = Self::resolve_local_model_path(root, pack, force_cpu, local_model);
            let name_lower = chosen_model
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_lowercase();
            let beam = if force_cpu {
                "1"
            } else if name_lower.contains("turbo") {
                "2"
            } else {
                "3"
            };
            cmd.arg("-m")
                .arg(&chosen_model)
                .args([
                    "--host",
                    "127.0.0.1",
                    "--port",
                    &port.to_string(),
                    "-t",
                    &threads,
                    "-l",
                    "auto",
                    "-bs",
                    beam,
                    "-bo",
                    beam,
                    "-nt",
                    "-sns",
                ]);
            if force_cpu {
                cmd.arg("--no-gpu");
            }
            let _ = fs::create_dir_all(root.join("voice"));
            let stderr_cfg = fs::File::create(&log_path)
                .map(Stdio::from)
                .unwrap_or_else(|_| Stdio::null());
            let mut child = cmd
                .creation_flags(CREATE_NO_WINDOW)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(stderr_cfg)
                .spawn()
                .map_err(|e| format!("Không chạy được whisper-server: {e}"))?;

            let addr: std::net::SocketAddr = format!("127.0.0.1:{port}").parse().unwrap();
            let mut exited_early = false;
            for _ in 0..150 {
                if std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok() {
                    return Ok(WhisperDaemon {
                        child,
                        port,
                        effective_cpu: force_cpu,
                        model_path: chosen_model,
                    });
                }
                if !matches!(child.try_wait(), Ok(None)) {
                    exited_early = true;
                    break;
                }
                thread::sleep(Duration::from_millis(200));
            }
            let _ = child.kill();
            let _ = child.wait();
            let tail = fs::read_to_string(&log_path)
                .ok()
                .map(|s| {
                    let lines: Vec<&str> = s.lines().rev().take(4).collect();
                    lines.into_iter().rev().collect::<Vec<_>>().join(" | ")
                })
                .filter(|s| !s.trim().is_empty());
            let detail = tail
                .map(|t| {
                    let brief: String = t.chars().take(260).collect();
                    format!(" ({brief})")
                })
                .unwrap_or_default();
            if exited_early {
                Err(format!("whisper-server thoát đột ngột khi nạp model{detail}"))
            } else {
                Err(format!("whisper-server không phản hồi kịp thời{detail}"))
            }
        };

        let daemon = match try_spawn(effective_cpu) {
            Ok(d) => d,
            Err(first_err) if !effective_cpu => {
                crate::diagnostics::log_event(
                    root,
                    "WARN",
                    "whisper",
                    &format!("GPU backend '{backend}' lỗi khởi động ({first_err}), tự động chuyển sang CPU."),
                );
                self.gpu_fallback_active.store(true, Ordering::SeqCst);
                try_spawn(true)?
            }
            Err(e) => return Err(e),
        };
        let port = daemon.port;
        *guard = Some(daemon);
        Ok(port)
    }

    pub async fn transcribe(
        &self,
        _client: &Client,
        root: &Path,
        wav_bytes: Vec<u8>,
        language: &str,
        backend: &str,
        local_model: &str,
        prompt: &str,
    ) -> Outcome<String> {
        let pack = load_pack(root).ok_or("Chưa cài Gói giọng nói trong Cài đặt.")?;

        let boundary = "----JarvisSttBoundary98412";
        let mut body = Vec::with_capacity(wav_bytes.len() + 1024);
        let add_field = |buf: &mut Vec<u8>, name: &str, val: &str| {
            let _ = write!(
                buf,
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{val}\r\n"
            );
        };
        add_field(&mut body, "response_format", "json");
        add_field(&mut body, "temperature", "0.0");
        add_field(&mut body, "language", language);
        if !prompt.is_empty() {
            add_field(&mut body, "prompt", prompt);
        }
        let _ = write!(
            &mut body,
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"speech.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        );
        body.extend_from_slice(&wav_bytes);
        let _ = write!(&mut body, "\r\n--{boundary}--\r\n");

        // Always bypass system proxy/VPN for loopback requests to local whisper-server.
        let local_client = Client::builder()
            .no_proxy()
            .connect_timeout(Duration::from_secs(5))
            .build()
            .map_err(|e| format!("Không khởi tạo được HTTP client cục bộ: {e}"))?;

        let send_once = |target_backend: &str, payload_body: Vec<u8>| {
            let pack_ref = &pack;
            let client_ref = &local_client;
            let model_owned = local_model.to_owned();
            let backend_owned = target_backend.to_owned();
            async move {
                let port = self.ensure_whisper(root, pack_ref, &backend_owned, &model_owned)?;
                let url = format!("http://127.0.0.1:{port}/inference");
                let timeout_secs = if backend_owned == "cpu" { 60 } else { 45 };
                let response = client_ref
                    .post(&url)
                    .header(
                        "Content-Type",
                        format!("multipart/form-data; boundary={boundary}"),
                    )
                    .timeout(Duration::from_secs(timeout_secs))
                    .body(payload_body)
                    .send()
                    .await
                    .map_err(|e| {
                        if e.is_timeout() {
                            format!(
                                "Dịch vụ nhận dạng cục bộ phản hồi quá lâu (>{timeout_secs}s). Hãy thử chuyển sang model nhẹ hơn (Whisper Small) hoặc Cloud STT."
                            )
                        } else if e.is_connect() {
                            format!(
                                "Không kết nối được tới dịch vụ nhận dạng cục bộ (whisper-server có thể đã bị dừng hoặc chặn): {e}"
                            )
                        } else {
                            format!("Không gửi được âm thanh tới dịch vụ nhận dạng cục bộ: {e}")
                        }
                    })?;
                if !response.status().is_success() {
                    return Err(format!(
                        "Dịch vụ nhận dạng trả mã lỗi HTTP {}.",
                        response.status().as_u16()
                    ));
                }
                let payload: Value = response
                    .json()
                    .await
                    .map_err(|_| "Phản hồi nhận dạng không đúng định dạng JSON.")?;
                Ok(payload["text"].as_str().unwrap_or("").trim().to_owned())
            }
        };

        let text = match send_once(backend, body.clone()).await {
            Ok(t) => t,
            Err(first_err) => {
                // Drop potentially crashed daemon before retrying.
                if let Ok(mut guard) = self.whisper.lock() {
                    let _ = guard.take();
                }
                if backend != "cpu" {
                    crate::diagnostics::log_event(
                        root,
                        "WARN",
                        "whisper",
                        &format!("STT '{backend}' lỗi ({first_err}), thử lại bằng CPU."),
                    );
                    self.gpu_fallback_active.store(true, Ordering::SeqCst);
                    send_once("cpu", body).await.map_err(|cpu_err| {
                        format!("{first_err} (Thử lại bằng CPU cũng thất bại: {cpu_err})")
                    })?
                } else {
                    return Err(first_err);
                }
            }
        };

        self.touch();
        Ok(sanitize_stt_text(&text))
    }

    pub async fn transcribe_cloud(
        &self,
        client: &Client,
        base_url: &str,
        api_key: &str,
        model: &str,
        wav_bytes: Vec<u8>,
        language: &str,
        prompt: &str,
    ) -> Outcome<String> {
        let base = base_url.trim().trim_end_matches('/');
        if base.is_empty() || api_key.trim().is_empty() {
            return Err("Chưa cấu hình URL hoặc API key cho Cloud STT.".into());
        }
        let boundary = "----JarvisCloudSttBoundary98412";
        let mut body = Vec::with_capacity(wav_bytes.len() + 1024);
        let add_field = |buf: &mut Vec<u8>, name: &str, val: &str| {
            let _ = write!(
                buf,
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{val}\r\n"
            );
        };
        add_field(&mut body, "model", if model.trim().is_empty() { "whisper-1" } else { model.trim() });
        add_field(&mut body, "response_format", "json");
        add_field(&mut body, "temperature", "0");
        if language != "auto" && !language.is_empty() {
            add_field(&mut body, "language", language);
        }
        if !prompt.is_empty() {
            add_field(&mut body, "prompt", prompt);
        }
        let _ = write!(
            &mut body,
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"speech.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        );
        body.extend_from_slice(&wav_bytes);
        let _ = write!(&mut body, "\r\n--{boundary}--\r\n");

        let url = format!("{base}/audio/transcriptions");
        let response = client
            .post(&url)
            .bearer_auth(api_key.trim())
            .header(
                "Content-Type",
                format!("multipart/form-data; boundary={boundary}"),
            )
            .timeout(Duration::from_secs(25))
            .body(body)
            .send()
            .await
            .map_err(|e| format!("Không kết nối được Cloud STT: {e}"))?;
        if !response.status().is_success() {
            let status = response.status().as_u16();
            let err_body = response.text().await.unwrap_or_default();
            let brief: String = err_body.trim().chars().take(180).collect();
            return Err(format!("Cloud STT lỗi HTTP {status}: {brief}"));
        }
        let payload: Value = response
            .json()
            .await
            .map_err(|_| "Phản hồi Cloud STT không đúng định dạng JSON.")?;
        let text = payload["text"].as_str().unwrap_or("").trim().to_owned();
        Ok(sanitize_stt_text(&text))
    }

    pub fn wait_for_oww_wake(
        &self,
        root: &Path,
        mic_name: &str,
        abort_signal: &AtomicBool,
        restart_signal: &AtomicBool,
        threshold: f32,
        max_duration: Duration,
    ) -> Outcome<Option<f32>> {
        let (python_exe, python_paths) = resolve_oww_python(root)
            .ok_or("Chưa có Python runtime (onnxruntime) cho openWakeWord.")?;
        let oww_dir = resolve_oww_dir(root)
            .ok_or("Chưa có bộ mô hình openWakeWord ONNX trong .local/wakeword.")?;

        // Ensure persistent openWakeWord worker process is running
        {
            let script_path = root.join("voice/oww_worker.py");
            let _ = fs::create_dir_all(root.join("voice"));
            let _ = fs::write(&script_path, OWW_WORKER_SCRIPT);

            let mut guard = self.oww.lock().unwrap();
            if guard
                .as_mut()
                .is_some_and(|d| !matches!(d.child.try_wait(), Ok(None)))
            {
                let _ = guard.take();
            }
            if guard.is_none() {
                let mut cmd = Command::new(&python_exe);
                cmd.args(["-X", "utf8", "-u"]).arg(&script_path);
                if !python_paths.is_empty() {
                    let joined = python_paths
                        .iter()
                        .map(|p| p.to_string_lossy().into_owned())
                        .collect::<Vec<_>>()
                        .join(";");
                    cmd.env("PYTHONPATH", joined);
                }
                cmd.env("JARVIS_OWW_DIR", &oww_dir);
                let mut child = cmd
                    .creation_flags(CREATE_NO_WINDOW)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                    .map_err(|e| format!("Không chạy được openWakeWord worker: {e}"))?;
                let stdin = child.stdin.take().unwrap();
                let mut stdout = BufReader::new(child.stdout.take().unwrap());
                let mut stderr_pipe = child.stderr.take();
                let mut ready = String::new();
                if let Err(e) = stdout.read_line(&mut ready) {
                    let _ = child.kill();
                    return Err(format!("openWakeWord worker không phản hồi: {e}"));
                }
                if !ready.contains("\"ready\": true") && !ready.contains("\"ready\":true") {
                    let mut err_detail = String::new();
                    if let Some(ref mut se) = stderr_pipe {
                        let _ = se.read_to_string(&mut err_detail);
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                    let tail: String = err_detail
                        .lines()
                        .last()
                        .unwrap_or("")
                        .chars()
                        .take(180)
                        .collect();
                    let extra = if tail.is_empty() {
                        ready.trim().to_owned()
                    } else {
                        tail
                    };
                    return Err(format!("openWakeWord lỗi khởi tạo: {extra}"));
                }
                *guard = Some(OwwDaemon {
                    child,
                    stdin,
                    stdout,
                });
            }
            if let Some(d) = guard.as_mut() {
                let _ = writeln!(d.stdin, r#"{{"cmd":"reset"}}"#);
                let _ = d.stdin.flush();
                let mut ack = String::new();
                let _ = d.stdout.read_line(&mut ack);
            }
        }

        let device_id = resolve_input_device(mic_name)?;
        let mut hwi = HWAVEIN::default();
        let mut sample_rate = 16_000u32;
        let mut opened = false;
        for candidate_sr in [16_000u32, 48_000] {
            let fmt = pcm_format(candidate_sr);
            let rc = unsafe {
                waveInOpen(
                    Some(&mut hwi),
                    device_id,
                    &fmt,
                    None,
                    None,
                    CALLBACK_NULL,
                )
            };
            if rc == 0 {
                sample_rate = candidate_sr;
                opened = true;
                break;
            }
        }
        if !opened {
            return Ok(None);
        }

        struct OwwMicGuard {
            hwi: HWAVEIN,
            buffers: Vec<(Box<WAVEHDR>, Box<[u8]>)>,
        }
        impl Drop for OwwMicGuard {
            fn drop(&mut self) {
                unsafe {
                    let _ = waveInStop(self.hwi);
                    let _ = waveInReset(self.hwi);
                    for (mut hdr, _buf) in self.buffers.drain(..) {
                        let _ = waveInUnprepareHeader(
                            self.hwi,
                            &mut *hdr,
                            std::mem::size_of::<WAVEHDR>() as u32,
                        );
                    }
                    let _ = waveInClose(self.hwi);
                }
            }
        }

        // 80 ms frames: 1280 samples @ 16 kHz, or 3840 samples @ 48 kHz (decimated 3:1 -> 1280 samples)
        let frame_samples = (sample_rate as usize * 80) / 1000;
        let frame_bytes = frame_samples * 2;
        let mut mic_guard = OwwMicGuard {
            hwi,
            buffers: Vec::with_capacity(10),
        };
        unsafe {
            for _ in 0..10 {
                let mut raw = vec![0u8; frame_bytes].into_boxed_slice();
                let mut hdr = Box::new(WAVEHDR {
                    lpData: PSTR(raw.as_mut_ptr()),
                    dwBufferLength: raw.len() as u32,
                    ..Default::default()
                });
                if waveInPrepareHeader(hwi, &mut *hdr, std::mem::size_of::<WAVEHDR>() as u32) != 0
                    || waveInAddBuffer(hwi, &mut *hdr, std::mem::size_of::<WAVEHDR>() as u32) != 0
                {
                    return Ok(None);
                }
                mic_guard.buffers.push((hdr, raw));
            }
            if waveInStart(hwi) != 0 {
                return Ok(None);
            }
        }

        let started = Instant::now();
        let buf_count = mic_guard.buffers.len();
        let mut next_buf = 0usize;
        let mut pcm16k_bytes = Vec::with_capacity(2560);

        while started.elapsed() < max_duration {
            if abort_signal.load(Ordering::SeqCst) || restart_signal.load(Ordering::SeqCst) {
                return Ok(None);
            }
            let mut got_frame = false;
            let mut checked = 0usize;
            while checked < buf_count {
                let (hdr, raw) = &mut mic_guard.buffers[next_buf];
                if (hdr.dwFlags & WHDR_DONE) == 0 {
                    break;
                }
                got_frame = true;
                checked += 1;
                let recorded = (hdr.dwBytesRecorded as usize).min(raw.len()) & !1;
                if recorded > 0 {
                    pcm16k_bytes.clear();
                    if sample_rate == 16_000 {
                        pcm16k_bytes.extend_from_slice(&raw[..recorded]);
                    } else {
                        // Clean 3:1 boxcar downsample 48 kHz -> 16 kHz
                        for trio in raw[..recorded].chunks_exact(6) {
                            let s0 = i16::from_le_bytes([trio[0], trio[1]]) as i32;
                            let s1 = i16::from_le_bytes([trio[2], trio[3]]) as i32;
                            let s2 = i16::from_le_bytes([trio[4], trio[5]]) as i32;
                            let avg = ((s0 + s1 + s2) / 3) as i16;
                            pcm16k_bytes.extend_from_slice(&avg.to_le_bytes());
                        }
                    }
                    let b64 = encode_base64(&pcm16k_bytes);
                    let req = json!({
                        "cmd": "chunk",
                        "pcm": b64,
                        "threshold": threshold,
                    });
                    let mut triggered_score: Option<f32> = None;
                    {
                        let mut guard = self.oww.lock().unwrap();
                        if let Some(d) = guard.as_mut() {
                            if writeln!(d.stdin, "{req}").is_err() || d.stdin.flush().is_err() {
                                let _ = guard.take();
                                return Err("openWakeWord worker bị ngắt kết nối.".into());
                            }
                            let mut resp = String::new();
                            match d.stdout.read_line(&mut resp) {
                                Ok(n) if n > 0 => {
                                    if let Ok(val) = serde_json::from_str::<Value>(resp.trim()) {
                                        if val["triggered"].as_bool() == Some(true) {
                                            triggered_score =
                                                Some(val["score"].as_f64().unwrap_or(0.5) as f32);
                                        }
                                    }
                                }
                                _ => {
                                    let _ = guard.take();
                                    return Err("openWakeWord worker dừng đột ngột.".into());
                                }
                            }
                        }
                    }
                    if let Some(score) = triggered_score {
                        return Ok(Some(score));
                    }
                }
                unsafe {
                    hdr.dwBytesRecorded = 0;
                    let _ = waveInAddBuffer(
                        mic_guard.hwi,
                        &mut **hdr,
                        std::mem::size_of::<WAVEHDR>() as u32,
                    );
                }
                next_buf = (next_buf + 1) % buf_count;
            }
            if !got_frame {
                thread::sleep(Duration::from_millis(12));
            }
        }
        Ok(None)
    }

    pub fn synthesize_into_channel(
        &self,
        client: &Client,
        root: &Path,
        text: &str,
        lang: &str,
        voice_name: &str,
        tts_provider: &str,
        cloud_tts: Option<&CloudTtsConfig>,
        gen: u64,
        tx: &std::sync::mpsc::Sender<(u32, Vec<i16>)>,
    ) -> Outcome<&'static str> {
        if text.trim().is_empty() || self.playback.current_generation() != gen {
            return Ok("idle");
        }
        self.touch();

        let try_local_python = |allow_sapi_inside_worker: bool| -> Outcome<Option<&'static str>> {
            let Some(rt) = discover_vieneu_runtime(root) else {
                return Ok(None);
            };
            let has_vieneu = rt.has_vieneu();
            let has_piper_vi = rt.piper_vi.as_ref().is_some_and(|p| p.is_file());
            let has_piper_en = rt.piper_en.as_ref().is_some_and(|p| p.is_file());
            if !allow_sapi_inside_worker {
                if lang == "vi"
                    && voice_name == "Piper (Nhẹ)"
                    && find_piper_standalone_exe(root).is_some()
                    && find_piper_standalone_model(root, "vi").is_some()
                {
                    return Ok(None);
                }
                if lang == "en" && voice_name == "English (Windows)" {
                    return Ok(None);
                }
                if lang == "vi" && !has_vieneu && !has_piper_vi {
                    return Ok(None);
                }
                if lang == "en" && voice_name == "Piper English" && !has_piper_en {
                    return Ok(None);
                }
            }

            let script_path = root.join("voice/tts_worker.py");
            let _ = fs::create_dir_all(root.join("voice"));
            let _ = fs::write(&script_path, TTS_WORKER_SCRIPT);
            let mut guard = self.tts.lock().unwrap();
            if guard
                .as_mut()
                .is_some_and(|d| !matches!(d.child.try_wait(), Ok(None)))
            {
                let _ = guard.take();
            }
            if guard.is_none() {
                let cfg = json!({
                    "has_vieneu": has_vieneu,
                    "vieneu_onnx_dir": rt.vieneu_onnx_dir,
                    "vieneu_codec_dir": rt.vieneu_codec_dir,
                    "piper_vi": rt.piper_vi,
                    "piper_en": rt.piper_en,
                });
                let mut cmd = Command::new(&rt.python_exe);
                cmd.args(["-X", "utf8", "-u"]).arg(&script_path);
                if !rt.python_paths.is_empty() {
                    let joined = rt
                        .python_paths
                        .iter()
                        .map(|p| p.to_string_lossy().into_owned())
                        .collect::<Vec<_>>()
                        .join(";");
                    cmd.env("PYTHONPATH", joined);
                }
                if let Some(hf) = &rt.hf_home {
                    cmd.env("HF_HOME", hf);
                    cmd.env("HF_HUB_OFFLINE", "1");
                }
                cmd.env("JARVIS_TTS_CONFIG", cfg.to_string());
                let mut child = cmd
                    .creation_flags(CREATE_NO_WINDOW)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                    .map_err(|e| format!("Không chạy được worker giọng đọc: {e}"))?;
                let stdin = child.stdin.take().unwrap();
                let mut stdout = BufReader::new(child.stdout.take().unwrap());
                let mut stderr_pipe = child.stderr.take();
                let mut ready_line = String::new();
                if let Err(e) = stdout.read_line(&mut ready_line) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("Worker giọng đọc không phản hồi: {e}"));
                }
                if !ready_line.contains("\"ready\"") {
                    let mut err_detail = String::new();
                    if let Some(ref mut se) = stderr_pipe {
                        let _ = se.read_to_string(&mut err_detail);
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                    let tail: String = err_detail
                        .lines()
                        .rev()
                        .find(|l| !l.trim().is_empty())
                        .unwrap_or("")
                        .trim()
                        .chars()
                        .take(180)
                        .collect();
                    let extra = if tail.is_empty() {
                        ready_line.trim().to_owned()
                    } else {
                        tail
                    };
                    return Err(format!("Worker giọng đọc lỗi khởi tạo: {extra}"));
                }
                if let Some(mut se) = stderr_pipe {
                    thread::spawn(move || {
                        let _ = std::io::copy(&mut se, &mut std::io::sink());
                    });
                }
                *guard = Some(TtsDaemon {
                    child,
                    stdin,
                    stdout,
                    next_id: 1,
                });
            }

            let daemon = guard.as_mut().unwrap();
            let req_id = daemon.next_id;
            daemon.next_id += 1;
            let req = json!({
                "id": req_id,
                "cmd": "speak",
                "text": text,
                "lang": lang,
                "voice": voice_name,
            });
            if writeln!(daemon.stdin, "{req}").is_err() || daemon.stdin.flush().is_err() {
                let _ = guard.take();
                return Err("Kết nối tới worker giọng đọc bị gián đoạn.".into());
            }
            loop {
                let mut line = String::new();
                let n = daemon
                    .stdout
                    .read_line(&mut line)
                    .map_err(|e| e.to_string())?;
                if n == 0 {
                    let _ = guard.take();
                    return Err("Worker giọng đọc đã dừng đột ngột.".into());
                }
                let msg: Value = serde_json::from_str(line.trim()).map_err(|e| e.to_string())?;
                if msg["id"].as_u64() != Some(req_id) {
                    continue;
                }
                if let Some(err) = msg["error"].as_str() {
                    return Err(err.to_owned());
                }
                if msg["done"].as_bool() == Some(true) {
                    break;
                }
                if self.playback.current_generation() != gen {
                    continue;
                }
                if let (Some(sr), Some(b64)) = (msg["sr"].as_u64(), msg["pcm"].as_str()) {
                    let bytes = decode_base64(b64)?;
                    let mut samples = Vec::with_capacity(bytes.len() / 2);
                    for chunk in bytes.chunks_exact(2) {
                        samples.push(i16::from_le_bytes([chunk[0], chunk[1]]));
                    }
                    if !samples.is_empty() && tx.send((sr as u32, samples)).is_err() {
                        break;
                    }
                }
            }
            self.touch();
            let label = if lang == "vi" && voice_name != "Piper (Nhẹ)" && has_vieneu {
                "VieNeu TTS"
            } else {
                "Gói Python cục bộ"
            };
            Ok(Some(label))
        };

        let try_piper_standalone = || -> Outcome<bool> {
            let Some(piper_exe) = find_piper_standalone_exe(root) else {
                return Ok(false);
            };
            let Some(model_path) = find_piper_standalone_model(root, lang) else {
                return Ok(false);
            };
            synthesize_piper_standalone(&piper_exe, &model_path, text, gen, &self.playback, tx)?;
            self.touch();
            Ok(true)
        };

        let try_cloud = || -> Outcome<bool> {
            let Some(cfg) = cloud_tts else {
                return Ok(false);
            };
            let (sr, samples) = synthesize_cloud_speech(client, cfg, text)?;
            if self.playback.current_generation() == gen && !samples.is_empty() {
                let _ = tx.send((sr, samples));
            }
            self.touch();
            Ok(true)
        };

        let run_sapi = || -> Outcome<&'static str> {
            let samples = synthesize_windows_speech_fallback(text, lang)?;
            if self.playback.current_generation() == gen && !samples.is_empty() {
                let _ = tx.send((22_050, samples));
            }
            Ok("Windows SAPI")
        };

        match tts_provider {
            "local_python" => {
                if let Some(label) = try_local_python(true)? {
                    Ok(label)
                } else {
                    Err("Chưa cài Gói giọng nói Python cục bộ.".into())
                }
            }
            "piper_standalone" => {
                if try_piper_standalone()? {
                    Ok("Piper Standalone")
                } else if lang == "en" {
                    run_sapi()
                } else {
                    Err("Chưa cài Giọng đọc tiếng Việt Piper Standalone. Hãy tải trong Cài đặt → Giọng nói.".into())
                }
            }
            "cloud" => {
                if try_cloud()? {
                    Ok("Cloud TTS")
                } else {
                    Err("Chưa cấu hình Base URL hoặc API key cho Cloud TTS.".into())
                }
            }
            "sapi" => run_sapi(),
            _ => {
                match try_local_python(false) {
                    Ok(Some(label)) => return Ok(label),
                    Ok(None) => {}
                    Err(e) => crate::diagnostics::log_event(
                        root,
                        "WARN",
                        "tts",
                        &format!("local_python fallback: {e}"),
                    ),
                }
                match try_piper_standalone() {
                    Ok(true) => return Ok("Piper Standalone"),
                    Ok(false) => {}
                    Err(e) => crate::diagnostics::log_event(
                        root,
                        "WARN",
                        "tts",
                        &format!("piper_standalone fallback: {e}"),
                    ),
                }
                if cloud_tts.is_some() {
                    match try_cloud() {
                        Ok(true) => return Ok("Cloud TTS"),
                        Ok(false) => {}
                        Err(e) => crate::diagnostics::log_event(
                            root,
                            "WARN",
                            "tts",
                            &format!("cloud_tts fallback: {e}"),
                        ),
                    }
                }
                run_sapi()
            }
        }
    }
}

#[derive(Clone, Default)]
pub struct CloudTtsConfig {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub voice: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct PiperStandaloneStatus {
    pub has_exe: bool,
    pub has_vi: bool,
    pub has_en: bool,
}

pub fn find_piper_standalone_exe(root: &Path) -> Option<PathBuf> {
    let mut candidates = vec![
        root.join("voice/piper/piper.exe"),
        root.join("voice/piper_standalone/piper.exe"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().take(6) {
            candidates.push(ancestor.join(".local/piper/piper.exe"));
            candidates.push(ancestor.join(".local/tts/piper/piper.exe"));
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn has_piper_model_pair(onnx: &Path) -> bool {
    if !onnx.is_file() {
        return false;
    }
    let json_sidecar = PathBuf::from(format!("{}.json", onnx.display()));
    json_sidecar.is_file()
}

pub fn find_piper_standalone_model(root: &Path, lang: &str) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if lang == "en" {
        candidates.push(root.join("voice/piper/en_US-lessac-medium.onnx"));
        if let Some(pack) = load_pack(root) {
            if let Some(p) = pack.piper_en {
                candidates.push(p);
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            for ancestor in exe.ancestors().take(6) {
                candidates.push(ancestor.join(".local/tts/en_US-lessac-medium.onnx"));
            }
        }
    } else {
        candidates.push(root.join("voice/piper/vi_VN-vais1000-medium.onnx"));
        if let Some(pack) = load_pack(root) {
            if let Some(p) = pack.piper_vi {
                candidates.push(p);
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            for ancestor in exe.ancestors().take(6) {
                candidates.push(ancestor.join(".local/tts/vi_VN-vais1000-medium.onnx"));
            }
        }
    }
    candidates.into_iter().find(|p| has_piper_model_pair(p))
}

pub fn piper_standalone_status(root: &Path) -> PiperStandaloneStatus {
    let has_exe = find_piper_standalone_exe(root).is_some();
    PiperStandaloneStatus {
        has_exe,
        has_vi: has_exe && find_piper_standalone_model(root, "vi").is_some(),
        has_en: has_exe && find_piper_standalone_model(root, "en").is_some(),
    }
}

pub fn is_whisper_vulkan_ready(root: &Path) -> bool {
    if let Some(pack) = load_pack(root) {
        if pack.whisper_server.is_file()
            && pack
                .whisper_server
                .parent()
                .is_some_and(|d| d.join("ggml-vulkan.dll").is_file())
        {
            return true;
        }
    }
    (root.join("voice/whisper_vulkan/whisper-server.exe").is_file()
        && root.join("voice/whisper_vulkan/ggml-vulkan.dll").is_file())
        || (root.join("voice/whisper/whisper-server.exe").is_file()
            && root.join("voice/whisper/ggml-vulkan.dll").is_file())
}

pub fn sanitize_piper_config(json_path: &Path) -> Outcome<bool> {
    let data = fs::read(json_path).map_err(|e| e.to_string())?;
    let mut val: Value = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    let Some(map) = val.get_mut("phoneme_id_map").and_then(Value::as_object_mut) else {
        return Ok(false);
    };
    let bad_keys: Vec<String> = map
        .keys()
        .filter(|k| k.chars().count() != 1)
        .cloned()
        .collect();
    if bad_keys.is_empty() {
        return Ok(false);
    }
    for key in bad_keys {
        map.remove(&key);
    }
    crate::write_json(json_path, &val)?;
    Ok(true)
}

fn read_piper_sample_rate(onnx_path: &Path) -> u32 {
    let json_path = PathBuf::from(format!("{}.json", onnx_path.display()));
    fs::read(&json_path)
        .ok()
        .and_then(|data| serde_json::from_slice::<Value>(&data).ok())
        .and_then(|v| v["audio"]["sample_rate"].as_u64())
        .filter(|&sr| (8_000..=96_000).contains(&sr))
        .map(|sr| sr as u32)
        .unwrap_or(22_050)
}

fn synthesize_piper_standalone(
    piper_exe: &Path,
    model_path: &Path,
    text: &str,
    gen: u64,
    playback: &PlaybackManager,
    tx: &std::sync::mpsc::Sender<(u32, Vec<i16>)>,
) -> Outcome<()> {
    let json_sidecar = PathBuf::from(format!("{}.json", model_path.display()));
    let _ = sanitize_piper_config(&json_sidecar);
    let sample_rate = read_piper_sample_rate(model_path);
    let mut cmd = Command::new(piper_exe);
    if let Some(dir) = piper_exe.parent() {
        cmd.current_dir(dir);
        let espeak_dir = dir.join("espeak-ng-data");
        if espeak_dir.is_dir() {
            cmd.arg("--espeak_data").arg(espeak_dir);
        }
    }
    cmd.arg("--model")
        .arg(model_path)
        .arg("--output_raw")
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Không khởi chạy được piper.exe: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(text.as_bytes());
        let _ = stdin.write_all(b"\n");
        let _ = stdin.flush();
    }
    let mut stdout = child
        .stdout
        .take()
        .ok_or("Không đọc được luồng âm thanh từ piper.exe.")?;
    let stderr_handle = child.stderr.take().map(|mut se| {
        thread::spawn(move || {
            let mut s = String::new();
            let _ = se.read_to_string(&mut s);
            s
        })
    });

    let mut buf = [0u8; 8192];
    let mut carry: Option<u8> = None;
    let mut emitted_any = false;
    loop {
        if playback.current_generation() != gen {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(());
        }
        let n = stdout.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        let mut slice: &[u8] = &buf[..n];
        let mut samples = Vec::with_capacity((n + 1) / 2);
        if let Some(prev) = carry.take() {
            samples.push(i16::from_le_bytes([prev, slice[0]]));
            slice = &slice[1..];
        }
        let chunks = slice.chunks_exact(2);
        if let Some(&rem) = chunks.remainder().first() {
            carry = Some(rem);
        }
        for pair in chunks {
            samples.push(i16::from_le_bytes([pair[0], pair[1]]));
        }
        if !samples.is_empty() {
            emitted_any = true;
            if tx.send((sample_rate, samples)).is_err() {
                let _ = child.kill();
                break;
            }
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let stderr_text = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    if !emitted_any && !status.success() {
        let brief: String = stderr_text
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim()
            .chars()
            .take(180)
            .collect();
        if brief.is_empty() {
            return Err("piper.exe không tạo được dữ liệu âm thanh.".into());
        }
        return Err(format!("piper.exe lỗi: {brief}"));
    }
    Ok(())
}

pub fn decode_wav_or_pcm(bytes: &[u8], fallback_sr: u32) -> Outcome<(u32, Vec<i16>)> {
    if bytes.is_empty() {
        return Err("Dữ liệu âm thanh rỗng.".into());
    }
    if bytes.len() >= 44 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        let mut audio_format = 1u16;
        let mut channels = 1u16;
        let mut sample_rate = fallback_sr;
        let mut bits_per_sample = 16u16;
        let mut pos = 12usize;
        let mut data_slice: Option<&[u8]> = None;

        while pos + 8 <= bytes.len() {
            let chunk_id = &bytes[pos..pos + 4];
            let chunk_size = u32::from_le_bytes([
                bytes[pos + 4],
                bytes[pos + 5],
                bytes[pos + 6],
                bytes[pos + 7],
            ]);
            let body_start = pos + 8;
            if chunk_id == b"fmt " {
                let fmt_end = (body_start + chunk_size as usize).min(bytes.len());
                let fmt = &bytes[body_start..fmt_end];
                if fmt.len() >= 16 {
                    audio_format = u16::from_le_bytes([fmt[0], fmt[1]]);
                    channels = u16::from_le_bytes([fmt[2], fmt[3]]).max(1);
                    sample_rate = u32::from_le_bytes([fmt[4], fmt[5], fmt[6], fmt[7]]);
                    bits_per_sample = u16::from_le_bytes([fmt[14], fmt[15]]);
                }
            } else if chunk_id == b"data" {
                let body_end = if chunk_size == 0
                    || chunk_size == u32::MAX
                    || body_start.saturating_add(chunk_size as usize) > bytes.len()
                {
                    bytes.len()
                } else {
                    body_start + chunk_size as usize
                };
                data_slice = Some(&bytes[body_start..body_end]);
                break;
            }
            let padded = (chunk_size as usize).saturating_add((chunk_size as usize) & 1);
            if body_start.checked_add(padded).is_none() {
                break;
            }
            pos = body_start + padded;
        }

        let raw = data_slice.ok_or("Tệp WAV không chứa vùng dữ liệu âm thanh (data chunk).")?;
        let ch = channels as usize;
        let mut mono = Vec::new();
        if audio_format == 1 && bits_per_sample == 16 {
            let frame_bytes = 2 * ch;
            mono.reserve(raw.len() / frame_bytes.max(2));
            for frame in raw.chunks_exact(frame_bytes) {
                let mut acc = 0i32;
                for c in 0..ch {
                    acc += i16::from_le_bytes([frame[c * 2], frame[c * 2 + 1]]) as i32;
                }
                mono.push((acc / ch as i32) as i16);
            }
            return Ok((sample_rate.max(8_000), mono));
        } else if audio_format == 3 && bits_per_sample == 32 {
            let frame_bytes = 4 * ch;
            mono.reserve(raw.len() / frame_bytes.max(4));
            for frame in raw.chunks_exact(frame_bytes) {
                let mut acc = 0.0f32;
                for c in 0..ch {
                    let f = f32::from_le_bytes([
                        frame[c * 4],
                        frame[c * 4 + 1],
                        frame[c * 4 + 2],
                        frame[c * 4 + 3],
                    ]);
                    acc += f;
                }
                let avg = (acc / ch as f32).clamp(-1.0, 1.0);
                mono.push((avg * 32767.0) as i16);
            }
            return Ok((sample_rate.max(8_000), mono));
        }
        return Err(format!(
            "Định dạng WAV chưa hỗ trợ (format={audio_format}, bits={bits_per_sample})."
        ));
    }

    let first_non_ws = bytes.iter().copied().find(|b| !b.is_ascii_whitespace());
    if matches!(first_non_ws, Some(b'{' | b'<')) {
        return Err("Phản hồi Cloud TTS không phải dữ liệu âm thanh PCM/WAV hợp lệ.".into());
    }
    let mut samples = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        samples.push(i16::from_le_bytes([pair[0], pair[1]]));
    }
    if samples.is_empty() {
        return Err("Dữ liệu âm thanh Cloud TTS quá ngắn.".into());
    }
    Ok((fallback_sr, samples))
}

fn synthesize_cloud_speech(
    client: &Client,
    cfg: &CloudTtsConfig,
    text: &str,
) -> Outcome<(u32, Vec<i16>)> {
    let base = cfg.base_url.trim().trim_end_matches('/');
    if base.is_empty() || cfg.api_key.trim().is_empty() {
        return Err("Chưa cấu hình URL hoặc API key cho Cloud TTS.".into());
    }
    let url = format!("{base}/audio/speech");
    let model = if cfg.model.trim().is_empty() {
        "tts-1"
    } else {
        cfg.model.trim()
    };
    let voice = if cfg.voice.trim().is_empty() {
        "alloy"
    } else {
        cfg.voice.trim()
    };
    let payload = json!({
        "model": model,
        "input": text,
        "voice": voice,
        "response_format": "wav",
    });
    let client_clone = client.clone();
    let api_key = cfg.api_key.trim().to_owned();
    let raw_bytes = tauri::async_runtime::block_on(async move {
        let resp = client_clone
            .post(&url)
            .bearer_auth(&api_key)
            .json(&payload)
            .timeout(Duration::from_secs(20))
            .send()
            .await
            .map_err(|e| format!("Không kết nối được Cloud TTS: {e}"))?;
        if !resp.status().is_success() {
            let code = resp.status().as_u16();
            let err_text = resp.text().await.unwrap_or_default();
            let brief: String = err_text.trim().chars().take(180).collect();
            return Err(format!("Cloud TTS lỗi HTTP {code}: {brief}"));
        }
        resp.bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| format!("Lỗi đọc âm thanh Cloud TTS: {e}"))
    })?;
    decode_wav_or_pcm(&raw_bytes, 24_000)
}

fn synthesize_windows_speech_fallback(text: &str, lang: &str) -> Outcome<Vec<i16>> {
    let script = concat!(
        "[Console]::InputEncoding = [System.Text.Encoding]::UTF8; ",
        "$text = [Console]::In.ReadToEnd(); ",
        "Add-Type -AssemblyName System.Speech; ",
        "$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer; ",
        "$prefix = if ($env:JARVIS_TTS_LANG -eq 'vi') { 'vi' } else { 'en' }; ",
        "$match = $synth.GetInstalledVoices() | Where-Object { $_.Enabled -and $_.VoiceInfo.Culture.Name -like \"$prefix*\" } | Select-Object -First 1; ",
        "if ($match) { $synth.SelectVoice($match.VoiceInfo.Name) }; ",
        "$ms = New-Object System.IO.MemoryStream; ",
        "$fmt = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(22050, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono); ",
        "$synth.SetOutputToAudioStream($ms, $fmt); ",
        "$synth.Speak($text); ",
        "[Console]::OpenStandardOutput().Write($ms.ToArray(), 0, [int]$ms.Length)"
    );
    let mut child = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("JARVIS_TTS_LANG", lang)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(text.as_bytes());
    }
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() || output.stdout.is_empty() {
        return Err("Không tạo được giọng đọc dự phòng trên Windows.".into());
    }
    let mut samples = Vec::with_capacity(output.stdout.len() / 2);
    for chunk in output.stdout.chunks_exact(2) {
        samples.push(i16::from_le_bytes([chunk[0], chunk[1]]));
    }
    Ok(samples)
}

const WHISPER_WIN_X64_ZIP: &str =
    "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip";
const WHISPER_VULKAN_WIN_X64_ZIP: &str =
    "https://github.com/lemonade-sdk/whisper.cpp-rocm/releases/download/v1.8.4/whisper-v1.8.4-windows-vulkan-x64.zip";
const PIPER_WIN_X64_ZIP: &str =
    "https://github.com/rhasspy/piper/releases/download/2023.11.14-2/piper_windows_amd64.zip";
const PIPER_VI_MODEL_BASE: &str =
    "https://huggingface.co/rhasspy/piper-voices/resolve/main/vi/vi_VN/vais1000/medium";
const PIPER_EN_MODEL_BASE: &str =
    "https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/lessac/medium";
const OWW_RELEASE_BASE: &str =
    "https://github.com/dscripka/openWakeWord/releases/download/v0.5.1";
const UV_WIN_X64_ZIP: &str =
    "https://github.com/astral-sh/uv/releases/latest/download/uv-x86_64-pc-windows-msvc.zip";
const VIENEU_ONNX_BASE: &str =
    "https://huggingface.co/pnnbao-ump/VieNeu-TTS-v3-Turbo/resolve/main/onnx_int8";
const MOSS_CODEC_BASE: &str =
    "https://huggingface.co/OpenMOSS-Team/MOSS-Audio-Tokenizer-Nano-ONNX/resolve/main";
const VIENEU_ONNX_FILES: [(&str, u64); 7] = [
    ("config.json", 200),
    ("tokenizer.json", 1_000),
    ("vieneu_prefill.onnx", 100_000),
    ("vieneu_decode_step.onnx", 100_000),
    ("vieneu_acoustic_cached.onnx", 500_000),
    ("vieneu_backbone_shared.data", 10_000_000),
    ("vieneu_v3_heads.npz", 5_000_000),
];
const MOSS_CODEC_FILES: [(&str, u64); 4] = [
    ("codec_browser_onnx_meta.json", 500),
    ("moss_audio_tokenizer_decode_full.onnx", 100_000),
    ("moss_audio_tokenizer_decode_step.onnx", 50_000),
    ("moss_audio_tokenizer_decode_shared.data", 10_000_000),
];

async fn stream_download_file(
    url: &str,
    destination: &Path,
    status: &Channel<String>,
    label: &str,
) -> Outcome<()> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let client = Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(90))
        .build()
        .map_err(|e| e.to_string())?;
    let response = client
        .get(url)
        .header("User-Agent", "Jarvis-Desktop/0.1")
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("Không tải được {label}: {e}"))?;
    let total = response.content_length().unwrap_or(0);
    let mut tmp = tempfile::NamedTempFile::new_in(destination.parent().unwrap())
        .map_err(|e| e.to_string())?;
    let mut stream = response.bytes_stream();
    let mut downloaded = 0u64;
    let mut next_report = 0u64;
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| format!("Lỗi tải {label}: {e}"))?;
        tmp.write_all(&bytes).map_err(|e| e.to_string())?;
        downloaded += bytes.len() as u64;
        if downloaded >= next_report {
            next_report = downloaded + 4 * 1024 * 1024;
            let mb = downloaded as f64 / (1024.0 * 1024.0);
            let msg = if total > 0 {
                let total_mb = total as f64 / (1024.0 * 1024.0);
                let pct = ((downloaded as f64 / total as f64) * 100.0).min(100.0);
                format!("Đang tải {label}: {mb:.1} / {total_mb:.1} MB ({pct:.0}%)")
            } else {
                format!("Đang tải {label}: {mb:.1} MB")
            };
            let _ = status.send(msg);
        }
    }
    tmp.flush().map_err(|e| e.to_string())?;
    let _ = fs::remove_file(destination);
    tmp.persist(destination).map_err(|e| e.error.to_string())?;
    Ok(())
}

fn extract_whisper_zip(zip_path: &Path, bin_dir: &Path) -> Outcome<PathBuf> {
    fs::create_dir_all(bin_dir).map_err(|e| e.to_string())?;
    let file = fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut server_path: Option<PathBuf> = None;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(name) = entry.enclosed_name().and_then(|p| p.file_name().map(|n| n.to_owned()))
        else {
            continue;
        };
        let lower = name.to_string_lossy().to_lowercase();
        if entry.is_file() && (lower == "whisper-server.exe" || lower.ends_with(".dll")) {
            let out_path = bin_dir.join(&name);
            let mut out = fs::File::create(&out_path).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            if lower == "whisper-server.exe" {
                server_path = Some(out_path);
            }
        }
    }
    server_path.ok_or_else(|| "Không tìm thấy whisper-server.exe trong gói đã tải.".into())
}

fn validate_ggml_model(path: &Path, label: &str) -> Outcome<()> {
    let meta = fs::metadata(path).map_err(|e| format!("Không kiểm tra được tệp {label}: {e}"))?;
    if meta.len() < 1_000_000 {
        let _ = fs::remove_file(path);
        return Err(format!("Tệp {label} tải về bị thiếu dung lượng ({} bytes).", meta.len()));
    }
    let mut f = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut magic = [0u8; 4];
    if f.read_exact(&mut magic).is_err()
        || !matches!(&magic, b"lmgg" | b"ggml" | b"ggmf" | b"ggjt")
    {
        let _ = fs::remove_file(path);
        return Err(format!("Tệp {label} không đúng định dạng model Whisper GGML."));
    }
    Ok(())
}

fn validate_onnx_file(path: &Path, label: &str) -> Outcome<()> {
    let meta = fs::metadata(path).map_err(|e| format!("Không kiểm tra được tệp {label}: {e}"))?;
    if meta.len() < 10_000 {
        let _ = fs::remove_file(path);
        return Err(format!("Tệp {label} tải về bị hỏng hoặc quá nhỏ."));
    }
    Ok(())
}

fn extract_piper_zip(zip_path: &Path, piper_dir: &Path) -> Outcome<PathBuf> {
    fs::create_dir_all(piper_dir).map_err(|e| e.to_string())?;
    let file = fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(enclosed) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let rel = enclosed.strip_prefix("piper").unwrap_or(&enclosed);
        if rel.as_os_str().is_empty() {
            continue;
        }
        let out_path = piper_dir.join(rel);
        if entry.is_dir() {
            fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = fs::File::create(&out_path).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        }
    }
    let exe = piper_dir.join("piper.exe");
    if !exe.is_file() {
        return Err("Không tìm thấy piper.exe sau khi giải nén gói Piper.".into());
    }
    Ok(exe)
}

async fn ensure_piper_runtime(voice_dir: &Path, status: &Channel<String>) -> Outcome<PathBuf> {
    let piper_dir = voice_dir.join("piper");
    let exe = piper_dir.join("piper.exe");
    if exe.is_file() && piper_dir.join("espeak-ng-data").is_dir() {
        return Ok(piper_dir);
    }
    let zip_path = voice_dir.join("piper_windows_amd64.zip");
    stream_download_file(
        PIPER_WIN_X64_ZIP,
        &zip_path,
        status,
        "piper.exe standalone (Windows x64)",
    )
    .await?;
    let _ = status.send("Đang giải nén piper.exe và dữ liệu phát âm espeak-ng…".into());
    extract_piper_zip(&zip_path, &piper_dir)?;
    let _ = fs::remove_file(&zip_path);
    Ok(piper_dir)
}

pub fn extract_uv_zip(zip_path: &Path, tools_dir: &Path) -> Outcome<PathBuf> {
    fs::create_dir_all(tools_dir).map_err(|e| e.to_string())?;
    let file = fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(name) = entry
            .enclosed_name()
            .and_then(|p| p.file_name().map(|n| n.to_owned()))
        else {
            continue;
        };
        if entry.is_file() && name.to_string_lossy().eq_ignore_ascii_case("uv.exe") {
            let out_path = tools_dir.join("uv.exe");
            let mut out = fs::File::create(&out_path).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            return Ok(out_path);
        }
    }
    Err("Không tìm thấy uv.exe trong gói đã tải.".into())
}

async fn ensure_uv_exe(voice_dir: &Path, status: &Channel<String>) -> Outcome<PathBuf> {
    let local_uv = voice_dir.join("tools/uv.exe");
    if local_uv.is_file() {
        return Ok(local_uv);
    }
    let has_path_uv = tauri::async_runtime::spawn_blocking(|| {
        Command::new("uv")
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .is_ok_and(|o| o.status.success())
    })
    .await
    .unwrap_or(false);
    if has_path_uv {
        return Ok(PathBuf::from("uv"));
    }

    let zip_path = voice_dir.join("uv-win-x64.zip");
    stream_download_file(
        UV_WIN_X64_ZIP,
        &zip_path,
        status,
        "trình cài đặt Python (uv.exe)",
    )
    .await?;
    let _ = status.send("Đang giải nén uv.exe…".into());
    let exe = extract_uv_zip(&zip_path, &voice_dir.join("tools"))?;
    let _ = fs::remove_file(&zip_path);
    Ok(exe)
}

fn format_cmd_tail(stderr: &[u8], stdout: &[u8]) -> String {
    let raw_err = String::from_utf8_lossy(stderr);
    let raw_out = String::from_utf8_lossy(stdout);
    raw_err
        .lines()
        .chain(raw_out.lines())
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim()
        .chars()
        .take(200)
        .collect()
}

pub async fn download_component(
    root: &Path,
    component: &str,
    status: &Channel<String>,
) -> Outcome<String> {
    let voice_dir = root.join("voice");
    fs::create_dir_all(&voice_dir).map_err(|e| e.to_string())?;

    if component == "python_onnx_runtime" {
        let _ = status.send("Bước 1/3: Đang chuẩn bị trình cài đặt Python (uv)…".into());
        let uv_exe = ensure_uv_exe(&voice_dir, status).await?;

        let py_dir = voice_dir.join("python");
        let uv_cache = voice_dir.join(".uv-cache");
        let python_exe = if let Some(existing) = find_first_matching(&py_dir, "python.exe", 3) {
            existing
        } else {
            let _ = status.send(
                "Bước 2/3: Đang tải Python 3.12 thu gọn vào thư mục Jarvis (~25 MB)…".into(),
            );
            fs::create_dir_all(&py_dir).map_err(|e| e.to_string())?;
            let uv_run = uv_exe.clone();
            let py_dir_run = py_dir.clone();
            let cache_run = uv_cache.clone();
            let out = tauri::async_runtime::spawn_blocking(move || {
                Command::new(&uv_run)
                    .args(["python", "install", "3.12", "--install-dir"])
                    .arg(&py_dir_run)
                    .args(["--no-bin", "--no-registry", "--no-config", "--cache-dir"])
                    .arg(&cache_run)
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .creation_flags(CREATE_NO_WINDOW)
                    .output()
            })
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| format!("Không chạy được uv để tải Python 3.12: {e}"))?;
            if !out.status.success() {
                let _ = fs::remove_dir_all(&uv_cache);
                let tail = format_cmd_tail(&out.stderr, &out.stdout);
                return Err(format!("Tải Python 3.12 thất bại: {tail}"));
            }
            find_first_matching(&py_dir, "python.exe", 3)
                .ok_or_else(|| "Không tìm thấy python.exe sau khi cài Python 3.12.".to_owned())?
        };

        let _ = status.send(
            "Bước 3/3: Đang cài onnxruntime & numpy vào thư mục Jarvis…".into(),
        );
        let py_deps = voice_dir.join("py-deps");
        fs::create_dir_all(&py_deps).map_err(|e| e.to_string())?;
        let pip_res = {
            let uv_run = uv_exe.clone();
            let py_run = python_exe.clone();
            let deps_run = py_deps.clone();
            let cache_run = uv_cache.clone();
            tauri::async_runtime::spawn_blocking(move || -> Outcome<()> {
                let out = Command::new(&uv_run)
                    .args(["pip", "install", "--no-config", "--cache-dir"])
                    .arg(&cache_run)
                    .arg("--python")
                    .arg(&py_run)
                    .arg("--target")
                    .arg(&deps_run)
                    .args(["--upgrade", "onnxruntime", "numpy"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .creation_flags(CREATE_NO_WINDOW)
                    .output()
                    .map_err(|e| format!("Không chạy được uv pip install: {e}"))?;
                if !out.status.success() {
                    let tail = format_cmd_tail(&out.stderr, &out.stdout);
                    return Err(format!("Cài onnxruntime & numpy thất bại: {tail}"));
                }
                Ok(())
            })
            .await
            .map_err(|e| e.to_string())?
        };
        let _ = fs::remove_dir_all(&uv_cache);
        pip_res?;

        let verify_py = python_exe.clone();
        let verify_deps = py_deps.clone();
        let verify_out = tauri::async_runtime::spawn_blocking(move || {
            Command::new(&verify_py)
                .args(["-X", "utf8", "-c", "import numpy, onnxruntime; print('PY_ONNX_OK')"])
                .env("PYTHONPATH", &verify_deps)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .creation_flags(CREATE_NO_WINDOW)
                .output()
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("Không chạy được Python kiểm tra ONNX: {e}"))?;
        let verify_stdout = String::from_utf8_lossy(&verify_out.stdout);
        if !verify_out.status.success() || !verify_stdout.contains("PY_ONNX_OK") {
            let tail = format_cmd_tail(&verify_out.stderr, &verify_out.stdout);
            return Err(format!("Xác minh Python + ONNX Runtime thất bại: {tail}"));
        }

        if let Some(mut pack) = load_pack(root) {
            pack.python_exe = Some(python_exe);
            if !pack.python_paths.contains(&py_deps) {
                pack.python_paths.push(py_deps);
            }
            let _ = crate::write_json(&voice_dir.join("pack.json"), &pack);
        }

        return Ok("Đã tải và cài xong Python 3.12 + ONNX Runtime (numpy). Giờ bạn có thể tải VieNeu-TTS hoặc openWakeWord.".into());
    }

    if component == "vieneu_python" {
        let Some((python_exe, base_paths)) = resolve_oww_python(root) else {
            return Err("Cần tải & cài “Python 3.12 + ONNX Runtime” ở mục 1 trước khi tải VieNeu-TTS v3 Turbo.".into());
        };
        let _ = status.send("Bước 1/4: Đang chuẩn bị trình cài đặt gói VieNeu…".into());
        let uv_exe = ensure_uv_exe(&voice_dir, status).await?;

        let _ = status.send(
            "Bước 2/4: Đang cài thư viện VieNeu-TTS (sea-g2p, tokenizers, soundfile, soxr)…".into(),
        );
        let deps_dir = voice_dir.join("vieneu-deps");
        let uv_cache = voice_dir.join(".uv-cache");
        fs::create_dir_all(&deps_dir).map_err(|e| e.to_string())?;
        let pip_res = {
            let uv_run = uv_exe.clone();
            let py_run = python_exe.clone();
            let deps_run = deps_dir.clone();
            let cache_run = uv_cache.clone();
            tauri::async_runtime::spawn_blocking(move || -> Outcome<()> {
                let step_a = Command::new(&uv_run)
                    .args(["pip", "install", "--no-config", "--cache-dir"])
                    .arg(&cache_run)
                    .arg("--python")
                    .arg(&py_run)
                    .arg("--target")
                    .arg(&deps_run)
                    .args(["--no-deps", "--upgrade", "vieneu"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .creation_flags(CREATE_NO_WINDOW)
                    .output()
                    .map_err(|e| format!("Không chạy được uv pip install vieneu: {e}"))?;
                if !step_a.status.success() {
                    let tail = format_cmd_tail(&step_a.stderr, &step_a.stdout);
                    return Err(format!("Cài gói vieneu thất bại: {tail}"));
                }

                let step_b = Command::new(&uv_run)
                    .args(["pip", "install", "--no-config", "--cache-dir"])
                    .arg(&cache_run)
                    .arg("--python")
                    .arg(&py_run)
                    .arg("--target")
                    .arg(&deps_run)
                    .args([
                        "--upgrade",
                        "sea-g2p",
                        "tokenizers",
                        "soundfile",
                        "soxr",
                        "PyYAML",
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .creation_flags(CREATE_NO_WINDOW)
                    .output()
                    .map_err(|e| format!("Không cài được thư viện phụ thuộc VieNeu: {e}"))?;
                if !step_b.status.success() {
                    let tail = format_cmd_tail(&step_b.stderr, &step_b.stdout);
                    return Err(format!("Cài thư viện sea-g2p / audio thất bại: {tail}"));
                }
                Ok(())
            })
            .await
            .map_err(|e| e.to_string())?
        };
        let _ = fs::remove_dir_all(&uv_cache);
        pip_res?;

        let onnx_dir = voice_dir.join("vieneu/onnx_int8");
        let codec_dir = voice_dir.join("vieneu/codec");
        fs::create_dir_all(&onnx_dir).map_err(|e| e.to_string())?;
        fs::create_dir_all(&codec_dir).map_err(|e| e.to_string())?;

        let total_files = VIENEU_ONNX_FILES.len() + MOSS_CODEC_FILES.len();
        let mut idx = 0usize;
        for (fname, min_bytes) in VIENEU_ONNX_FILES {
            idx += 1;
            let dest = onnx_dir.join(fname);
            if dest.is_file() && fs::metadata(&dest).is_ok_and(|m| m.len() >= min_bytes) {
                continue;
            }
            let url = format!("{VIENEU_ONNX_BASE}/{fname}");
            let label = format!("Bước 3/4 · VieNeu ({idx}/{total_files}): {fname}");
            stream_download_file(&url, &dest, status, &label).await?;
            let actual = fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
            if actual < min_bytes {
                let _ = fs::remove_file(&dest);
                return Err(format!(
                    "Tệp {fname} tải về bị thiếu dung lượng ({actual} bytes)."
                ));
            }
        }
        for (fname, min_bytes) in MOSS_CODEC_FILES {
            idx += 1;
            let dest = codec_dir.join(fname);
            if dest.is_file() && fs::metadata(&dest).is_ok_and(|m| m.len() >= min_bytes) {
                continue;
            }
            let url = format!("{MOSS_CODEC_BASE}/{fname}");
            let label = format!("Bước 3/4 · Codec ({idx}/{total_files}): {fname}");
            stream_download_file(&url, &dest, status, &label).await?;
            let actual = fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
            if actual < min_bytes {
                let _ = fs::remove_file(&dest);
                return Err(format!(
                    "Tệp {fname} tải về bị thiếu dung lượng ({actual} bytes)."
                ));
            }
        }

        let _ = status.send("Bước 4/4: Đang xác minh gói giọng nói VieNeu-TTS v3 Turbo…".into());
        fs::write(voice_dir.join("tts_worker.py"), TTS_WORKER_SCRIPT)
            .map_err(|e| e.to_string())?;
        let mut combined_paths = vec![deps_dir.clone()];
        for p in base_paths {
            if !combined_paths.contains(&p) {
                combined_paths.push(p);
            }
        }
        let py_path_joined = combined_paths
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(";");
        let verify_py = python_exe.clone();
        let verify_out = tauri::async_runtime::spawn_blocking(move || {
            Command::new(&verify_py)
                .args([
                    "-X",
                    "utf8",
                    "-c",
                    "import numpy, onnxruntime, tokenizers, sea_g2p; from vieneu.v3turbo import V3TurboVieNeuTTS; print('VIENEU_OK')",
                ])
                .env("PYTHONPATH", &py_path_joined)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .creation_flags(CREATE_NO_WINDOW)
                .output()
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("Không chạy được Python kiểm tra VieNeu: {e}"))?;
        let verify_stdout = String::from_utf8_lossy(&verify_out.stdout);
        if !verify_out.status.success() || !verify_stdout.contains("VIENEU_OK") {
            let tail = format_cmd_tail(&verify_out.stderr, &verify_out.stdout);
            return Err(format!("Xác minh VieNeu-TTS thất bại: {tail}"));
        }

        if let Some(mut pack) = load_pack(root) {
            pack.python_exe = Some(python_exe);
            pack.python_paths = combined_paths;
            pack.vieneu_onnx_dir = Some(onnx_dir);
            pack.vieneu_codec_dir = Some(codec_dir);
            let _ = crate::write_json(&voice_dir.join("pack.json"), &pack);
        }

        return Ok("Đã tải và cài xong VieNeu-TTS v3 Turbo (5 giọng Việt Nam/Nữ: Hải Đăng, Thiện Minh, Trúc Ly, Mai Anh, Thùy Dung).".into());
    }

    if component == "openwakeword" {
        if !has_python_onnx_runtime(root) {
            return Err("Cần tải & cài “Python 3.12 + ONNX Runtime” ở mục 1 trước khi tải openWakeWord ONNX.".into());
        }
        let oww_dir = voice_dir.join("oww");
        fs::create_dir_all(&oww_dir).map_err(|e| e.to_string())?;
        for fname in [
            "melspectrogram.onnx",
            "embedding_model.onnx",
            "hey_jarvis_v0.1.onnx",
        ] {
            let url = format!("{OWW_RELEASE_BASE}/{fname}");
            let dest = oww_dir.join(fname);
            stream_download_file(&url, &dest, status, fname).await?;
            validate_onnx_file(&dest, fname)?;
        }
        return Ok("Đã tải xong bộ openWakeWord ONNX (Hey Jarvis).".into());
    }

    if component == "piper_vi_standalone" || component == "piper_en_standalone" {
        let piper_dir = ensure_piper_runtime(&voice_dir, status).await?;
        let (base_url, model_stem, label) = if component == "piper_en_standalone" {
            (
                PIPER_EN_MODEL_BASE,
                "en_US-lessac-medium.onnx",
                "Giọng tiếng Anh Piper (en_US-lessac-medium)",
            )
        } else {
            (
                PIPER_VI_MODEL_BASE,
                "vi_VN-vais1000-medium.onnx",
                "Giọng tiếng Việt Piper (vi_VN-vais1000-medium)",
            )
        };
        let onnx_dest = piper_dir.join(model_stem);
        let json_name = format!("{model_stem}.json");
        let json_dest = piper_dir.join(&json_name);
        stream_download_file(
            &format!("{base_url}/{model_stem}"),
            &onnx_dest,
            status,
            label,
        )
        .await?;
        validate_onnx_file(&onnx_dest, label)?;
        stream_download_file(
            &format!("{base_url}/{json_name}"),
            &json_dest,
            status,
            &json_name,
        )
        .await?;
        sanitize_piper_config(&json_dest)?;
        if let Some(mut pack) = load_pack(root) {
            if component == "piper_en_standalone" {
                pack.piper_en = Some(onnx_dest);
            } else {
                pack.piper_vi = Some(onnx_dest);
            }
            let _ = crate::write_json(&voice_dir.join("pack.json"), &pack);
        }
        return Ok(format!(
            "Đã cài xong {label} (chạy độc lập bằng piper.exe, không cần Python)."
        ));
    }

    if component == "whisper_vulkan_gpu" {
        let vk_dir = voice_dir.join("whisper_vulkan");
        let zip_path = voice_dir.join("whisper-vulkan-win-x64.zip");
        stream_download_file(
            WHISPER_VULKAN_WIN_X64_ZIP,
            &zip_path,
            status,
            "whisper-server.exe hỗ trợ GPU Vulkan (NVIDIA / AMD / Intel)",
        )
        .await?;
        let _ = status.send("Đang giải nén runtime Whisper Vulkan GPU…".into());
        let vulkan_exe = extract_whisper_zip(&zip_path, &vk_dir)?;
        let _ = fs::remove_file(&zip_path);

        let existing_pack = load_pack(root);
        let models_dir = voice_dir.join("models");
        fs::create_dir_all(&models_dir).map_err(|e| e.to_string())?;

        let stt_model = if let Some(ref p) = existing_pack
            .as_ref()
            .filter(|p| p.stt_model.is_file() && fs::metadata(&p.stt_model).is_ok_and(|m| m.len() > 0))
        {
            p.stt_model.clone()
        } else if let Some(found) = find_nonempty_stt_in_dir(&models_dir) {
            found
        } else {
            let small = models_dir.join("ggml-small-q5_1.bin");
            stream_download_file(
                "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin",
                &small,
                status,
                "Whisper Small Q5_1",
            )
            .await?;
            validate_ggml_model(&small, "Whisper Small Q5_1")?;
            small
        };

        let updated_pack = if let Some(mut pack) = existing_pack {
            pack.whisper_server = vulkan_exe;
            pack.stt_model = stt_model;
            pack
        } else {
            VoicePack {
                whisper_server: vulkan_exe,
                stt_model,
                python_exe: None,
                python_paths: Vec::new(),
                hf_home: None,
                vieneu_onnx_dir: None,
                vieneu_codec_dir: None,
                piper_vi: find_piper_standalone_model(root, "vi"),
                piper_en: find_piper_standalone_model(root, "en"),
            }
        };
        crate::write_json(&voice_dir.join("pack.json"), &updated_pack)?;
        return Ok("Đã cài xong Whisper GPU Vulkan (tự động tăng tốc NVIDIA/AMD/Intel và dự phòng CPU).".into());
    }

    let (model_file, model_label) = stt_model_catalog_spec(component)
        .ok_or("Gói giọng nói yêu cầu tải không hợp lệ.")?;

    let existing_pack = load_pack(root);
    let models_dir = voice_dir.join("models");
    fs::create_dir_all(&models_dir).map_err(|e| e.to_string())?;

    // Ensure whisper-server.exe runtime exists (prefer Vulkan build if already installed)
    let whisper_server = if voice_dir.join("whisper_vulkan/whisper-server.exe").is_file() {
        voice_dir.join("whisper_vulkan/whisper-server.exe")
    } else if let Some(p) = existing_pack
        .as_ref()
        .filter(|p| p.whisper_server.is_file())
    {
        p.whisper_server.clone()
    } else {
        let bin_dir = voice_dir.join("whisper");
        let existing_exe = bin_dir.join("whisper-server.exe");
        if existing_exe.is_file() {
            existing_exe
        } else {
            let zip_path = voice_dir.join("whisper-bin-x64.zip");
            stream_download_file(
                WHISPER_WIN_X64_ZIP,
                &zip_path,
                status,
                "whisper-server.exe (Windows x64)",
            )
            .await?;
            let _ = status.send("Đang giải nén whisper-server.exe…".into());
            let exe = extract_whisper_zip(&zip_path, &bin_dir)?;
            let _ = fs::remove_file(&zip_path);
            exe
        }
    };

    let model_dest = models_dir.join(model_file);
    let model_url = format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/{model_file}");
    stream_download_file(&model_url, &model_dest, status, model_label).await?;
    validate_ggml_model(&model_dest, model_label)?;

    let updated_pack = if let Some(mut pack) = existing_pack {
        pack.whisper_server = whisper_server;
        if !pack.stt_model.is_file() {
            pack.stt_model = model_dest.clone();
        }
        pack
    } else {
        VoicePack {
            whisper_server,
            stt_model: model_dest.clone(),
            python_exe: None,
            python_paths: Vec::new(),
            hf_home: None,
            vieneu_onnx_dir: None,
            vieneu_codec_dir: None,
            piper_vi: find_piper_standalone_model(root, "vi"),
            piper_en: find_piper_standalone_model(root, "en"),
        }
    };
    crate::write_json(&voice_dir.join("pack.json"), &updated_pack)?;
    Ok(format!("Đã tải và cài xong {model_label} ({model_file})."))
}

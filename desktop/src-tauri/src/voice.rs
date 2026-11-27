use crate::chat::Outcome;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Write},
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
    pub headphone_mode: bool,
    pub stt_backend: String,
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
            headphone_mode: false,
            stt_backend: "auto".into(),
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

fn prepare_speech_pcm(sample_rate: u32, raw: &[i16]) -> Vec<i16> {
    if raw.is_empty() {
        return Vec::new();
    }
    let window = (sample_rate as usize / 50).max(1); // 20 ms window
    let total_windows = raw.len() / window;
    let mut first_voice = None;
    let mut last_voice = None;
    for w in 0..total_windows {
        let slice = &raw[w * window..(w + 1) * window];
        if frame_rms(slice) >= 85.0 {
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
            let end = ((l + 1 + post_pad) * window).min(raw.len());
            &raw[start..end]
        }
        _ => raw,
    };
    let peak = trimmed
        .iter()
        .map(|&x| (x as i32).abs())
        .max()
        .unwrap_or(0);
    if peak > 0 && peak < 12_000 {
        let gain = (12_000.0 / peak as f32).min(8.0);
        trimmed
            .iter()
            .map(|&x| ((x as f32) * gain).round().clamp(-32767.0, 32767.0) as i16)
            .collect()
    } else {
        trimmed.to_vec()
    }
}

pub fn record_utterance(
    mic_name: &str,
    stop_signal: &AtomicBool,
    cancel_signal: &AtomicBool,
    auto_vad_stop: bool,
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
    let mut speech_frames = 0u32;
    let mut silence_ms = 0u32;
    let buf_count = guard.buffers.len();
    let mut next_buf = 0usize;

    while started.elapsed() < max_duration {
        if cancel_signal.load(Ordering::SeqCst) {
            return Ok(None);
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
                let rms = frame_rms(&pcm[start_idx..]);
                if rms >= 95.0 {
                    speech_frames += 1;
                    silence_ms = 0;
                } else if speech_frames > 0 {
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
        if auto_vad_stop && speech_frames >= 3 && silence_ms >= 900 {
            break;
        }
        if !got_frame {
            thread::sleep(Duration::from_millis(14));
        }
    }

    drop(guard);
    let min_samples = (sample_rate as usize) / 7;
    if cancel_signal.load(Ordering::SeqCst) || speech_frames == 0 || pcm.len() < min_samples {
        return Ok(None);
    }
    let normalized = prepare_speech_pcm(sample_rate, &pcm);
    Ok(Some(encode_wav(sample_rate, &normalized)))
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
                let mut frame_peak = 0i32;
                for chunk in raw[..recorded].chunks_exact(2) {
                    let s = i16::from_le_bytes([chunk[0], chunk[1]]);
                    frame_peak = frame_peak.max((s as i32).abs());
                    pcm.push(s);
                }
                let rms = frame_rms(&pcm[start_idx..]);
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
    Ok(Some(encode_wav(sample_rate, &prepared)))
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
        "đăng ký kênh",
        "cảm ơn các bạn đã theo dõi",
        "cảm ơn các bạn đã xem",
        "thank you for watching",
        "thanks for watching",
        "subtitles by",
        "amara.org",
        "ďakujem za pozornosť",
        "danke für's zuschauen",
        "sous-titres",
    ];
    patterns.iter().any(|p| lower.contains(p))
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
        self.whisper_server.is_file() && self.stt_model.is_file()
    }
}

pub fn load_pack(root: &Path) -> Option<VoicePack> {
    let path = root.join("voice/pack.json");
    let data = fs::read(path).ok()?;
    let pack: VoicePack = serde_json::from_slice(&data).ok()?;
    pack.is_valid().then_some(pack)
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
        base.join("whisper-server.exe"),
    ]
    .into_iter()
    .find(|p| p.is_file())
    .or_else(|| find_first_matching(&base, "whisper-server.exe", 4))
    .ok_or("Không tìm thấy whisper-server.exe trong thư mục đã chọn.")?;

    let stt_model = [
        base.join("models/ggml-large-v3-turbo-q5_0.bin"),
        base.join("ggml-large-v3-turbo-q5_0.bin"),
        base.join("models/ggml-small-q5_1.bin"),
        base.join("ggml-small-q5_1.bin"),
    ]
    .into_iter()
    .find(|p| p.is_file())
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
            4,
        )
        .and_then(|f| f.parent().map(Path::to_path_buf))
    });
    let vieneu_codec_dir = hf_home.as_ref().and_then(|hf| {
        find_first_matching(
            &hf.join("hub/models--OpenMOSS-Team--MOSS-Audio-Tokenizer-Nano-ONNX"),
            "moss_audio_tokenizer_decode_full.onnx",
            4,
        )
        .and_then(|f| f.parent().map(Path::to_path_buf))
    });

    let piper_vi = [
        base.join("tts/vi_VN-vais1000-medium.onnx"),
        base.join("vi_VN-vais1000-medium.onnx"),
    ]
    .into_iter()
    .find(|p| p.is_file());
    let piper_en = find_first_matching(&base.join("tts"), "en_US-lessac-medium.onnx", 2);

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

struct WhisperDaemon {
    child: Child,
    port: u16,
    backend: String,
}

impl Drop for WhisperDaemon {
    fn drop(&mut self) {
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
    last_used_ms: AtomicU64,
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
            last_used_ms: AtomicU64::new(0),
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
        let _ = self.whisper.lock().unwrap().take();
        let _ = self.tts.lock().unwrap().take();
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

    pub fn warmup_whisper(&self, root: &Path, backend: &str) {
        if let Some(pack) = load_pack(root) {
            let _ = self.ensure_whisper(&pack, backend);
        }
    }

    fn ensure_whisper(&self, pack: &VoicePack, backend: &str) -> Outcome<u16> {
        self.touch();
        let wanted_cpu = backend == "cpu";
        let mut guard = self.whisper.lock().unwrap();
        if let Some(daemon) = guard.as_mut() {
            if matches!(daemon.child.try_wait(), Ok(None)) && daemon.backend == backend {
                return Ok(daemon.port);
            }
            let _ = guard.take();
        }

        let try_spawn = |force_cpu: bool| -> Outcome<WhisperDaemon> {
            let listener =
                std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
            let port = listener.local_addr().map_err(|e| e.to_string())?.port();
            drop(listener);

            let mut cmd = Command::new(&pack.whisper_server);
            if let Some(bin_dir) = pack.whisper_server.parent() {
                cmd.current_dir(bin_dir);
            }
            // On CPU / low-VRAM workspaces, prefer the fast small model + greedy decoding
            // so wake-word and voice commands respond in ~1s instead of 10s+.
            let chosen_model = if force_cpu {
                pack.stt_model
                    .parent()
                    .map(|dir| dir.join("ggml-small-q5_1.bin"))
                    .filter(|p| p.is_file())
                    .unwrap_or_else(|| pack.stt_model.clone())
            } else {
                pack.stt_model.clone()
            };
            let beam = if force_cpu { "1" } else { "2" };
            cmd.arg("-m")
                .arg(&chosen_model)
                .args([
                    "--host",
                    "127.0.0.1",
                    "--port",
                    &port.to_string(),
                    "-t",
                    "6",
                    "-l",
                    "vi",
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
            let mut child = cmd
                .creation_flags(CREATE_NO_WINDOW)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("Không chạy được whisper-server: {e}"))?;

            let addr = format!("127.0.0.1:{port}");
            for _ in 0..75 {
                if std::net::TcpStream::connect_timeout(
                    &addr.parse().unwrap(),
                    Duration::from_millis(120),
                )
                .is_ok()
                {
                    return Ok(WhisperDaemon {
                        child,
                        port,
                        backend: backend.to_owned(),
                    });
                }
                if !matches!(child.try_wait(), Ok(None)) {
                    break;
                }
                thread::sleep(Duration::from_millis(200));
            }
            let _ = child.kill();
            let _ = child.wait();
            Err("whisper-server không phản hồi kịp thời.".into())
        };

        let daemon = match try_spawn(wanted_cpu) {
            Ok(d) => d,
            Err(_) if backend == "auto" => try_spawn(true)?,
            Err(e) => return Err(e),
        };
        let port = daemon.port;
        *guard = Some(daemon);
        Ok(port)
    }

    pub async fn transcribe(
        &self,
        client: &Client,
        root: &Path,
        wav_bytes: Vec<u8>,
        language: &str,
        backend: &str,
        prompt: &str,
    ) -> Outcome<String> {
        let pack = load_pack(root).ok_or("Chưa cài Gói giọng nói trong Cài đặt.")?;
        let pack_clone = pack;
        let backend_owned = backend.to_owned();
        let port = {
            let port_res = self.ensure_whisper(&pack_clone, &backend_owned);
            port_res?
        };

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

        let url = format!("http://127.0.0.1:{port}/inference");
        let response = client
            .post(&url)
            .header(
                "Content-Type",
                format!("multipart/form-data; boundary={boundary}"),
            )
            .timeout(Duration::from_secs(30))
            .body(body)
            .send()
            .await
            .map_err(|_| "Không gửi được âm thanh tới dịch vụ nhận dạng cục bộ.")?;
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
        let text = payload["text"].as_str().unwrap_or("").trim().to_owned();
        self.touch();
        if is_whisper_hallucination(&text) {
            return Ok(String::new());
        }
        Ok(text)
    }

    pub fn synthesize_into_channel(
        &self,
        root: &Path,
        text: &str,
        lang: &str,
        voice_name: &str,
        gen: u64,
        tx: &std::sync::mpsc::Sender<(u32, Vec<i16>)>,
    ) -> Outcome<()> {
        if text.trim().is_empty() || self.playback.current_generation() != gen {
            return Ok(());
        }
        self.touch();
        let script_path = root.join("voice/tts_worker.py");
        if let Some(pack) = load_pack(root) {
            if let Some(python_exe) = &pack.python_exe {
                if !script_path.is_file() {
                    let _ = fs::create_dir_all(root.join("voice"));
                    let _ = fs::write(&script_path, TTS_WORKER_SCRIPT);
                }
                let mut guard = self.tts.lock().unwrap();
                if guard
                    .as_mut()
                    .is_some_and(|d| !matches!(d.child.try_wait(), Ok(None)))
                {
                    let _ = guard.take();
                }
                if guard.is_none() {
                    let has_vieneu =
                        pack.vieneu_onnx_dir.is_some() && !pack.python_paths.is_empty();
                    let cfg = json!({
                        "has_vieneu": has_vieneu,
                        "vieneu_onnx_dir": pack.vieneu_onnx_dir,
                        "vieneu_codec_dir": pack.vieneu_codec_dir,
                        "piper_vi": pack.piper_vi,
                        "piper_en": pack.piper_en,
                    });
                    let mut cmd = Command::new(python_exe);
                    cmd.args(["-X", "utf8", "-u"]).arg(&script_path);
                    if !pack.python_paths.is_empty() {
                        let joined = pack
                            .python_paths
                            .iter()
                            .map(|p| p.to_string_lossy().into_owned())
                            .collect::<Vec<_>>()
                            .join(";");
                        cmd.env("PYTHONPATH", joined);
                    }
                    if let Some(hf) = &pack.hf_home {
                        cmd.env("HF_HOME", hf);
                        cmd.env("HF_HUB_OFFLINE", "1");
                    }
                    cmd.env("JARVIS_TTS_CONFIG", cfg.to_string());
                    let mut child = cmd
                        .creation_flags(CREATE_NO_WINDOW)
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .stderr(Stdio::null())
                        .spawn()
                        .map_err(|e| format!("Không chạy được worker giọng đọc: {e}"))?;
                    let stdin = child.stdin.take().unwrap();
                    let mut stdout = BufReader::new(child.stdout.take().unwrap());
                    let mut ready_line = String::new();
                    stdout
                        .read_line(&mut ready_line)
                        .map_err(|e| format!("Worker giọng đọc không phản hồi: {e}"))?;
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
                    let msg: Value =
                        serde_json::from_str(line.trim()).map_err(|e| e.to_string())?;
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
                        // Drain remaining chunks quietly without forwarding to speaker.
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
                return Ok(());
            }
        }

        // Fallback to offline Windows SpeechSynthesizer when Python TTS pack is absent.
        let samples = synthesize_windows_speech_fallback(text, lang)?;
        if self.playback.current_generation() == gen && !samples.is_empty() {
            let _ = tx.send((22_050, samples));
        }
        Ok(())
    }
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

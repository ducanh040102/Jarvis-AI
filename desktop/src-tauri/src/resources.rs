use crate::chat::Outcome;
use crate::{local, voice, Settings};
use serde::Serialize;
use std::{
    collections::HashSet,
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Clone, Debug, Serialize)]
pub struct ResourceFolderInfo {
    pub id: String,
    pub label: String,
    pub path: String,
    pub exists: bool,
    pub size_bytes: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct DownloadedResourceItem {
    pub id: String,
    pub category: String,
    pub name: String,
    pub detail: String,
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub active: bool,
    pub managed: bool,
    pub removable: bool,
    pub remove_kind: String,
    pub remove_target: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct DownloadedResourcesOverview {
    pub root_dir: String,
    pub total_managed_bytes: u64,
    pub total_items: usize,
    pub folders: Vec<ResourceFolderInfo>,
    pub items: Vec<DownloadedResourceItem>,
}

pub fn clean_display_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let stripped = if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        raw.into_owned()
    };
    if cfg!(windows) {
        stripped.replace('/', r"\")
    } else {
        stripped
    }
}

fn friendly_stt_label(fname: &str) -> String {
    match fname.to_ascii_lowercase().as_str() {
        "ggml-small-q5_1.bin" => "Whisper Small Q5_1".to_owned(),
        "ggml-large-v3-turbo-q5_0.bin" => "Whisper Large v3 Turbo Q5_0".to_owned(),
        "ggml-large-v3-turbo-q8_0.bin" => "Whisper Large v3 Turbo Q8_0".to_owned(),
        "ggml-large-v3-q5_0.bin" => "Whisper Large v3 Q5_0".to_owned(),
        "ggml-large-v3-q8_0.bin" => "Whisper Large v3 Q8_0".to_owned(),
        "ggml-medium-q5_0.bin" => "Whisper Medium Q5_0".to_owned(),
        "ggml-phowhisper-large-q8_0.bin" => "PhoWhisper Large Q8_0".to_owned(),
        _ => fname.to_owned(),
    }
}

fn stt_component_id_for_file(fname: &str) -> Option<&'static str> {
    match fname.to_ascii_lowercase().as_str() {
        "ggml-small-q5_1.bin" => Some("whisper_small_q5"),
        "ggml-large-v3-turbo-q5_0.bin" => Some("whisper_turbo_q5"),
        "ggml-large-v3-turbo-q8_0.bin" => Some("whisper_turbo_q8"),
        "ggml-large-v3-q5_0.bin" => Some("whisper_large_v3_q5"),
        _ => None,
    }
}

fn file_size_or_zero(path: &Path) -> u64 {
    fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

fn dir_has_any_file(path: &Path) -> bool {
    if !path.is_dir() {
        return false;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return false;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            return true;
        }
        if p.is_dir() && dir_has_any_file(&p) {
            return true;
        }
    }
    false
}

fn dedup_path_key(path: &Path) -> String {
    let resolved = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    clean_display_path(&resolved).to_ascii_lowercase()
}

pub fn collect_downloaded_resources(root: &Path, settings: &Settings) -> DownloadedResourcesOverview {
    let qwen_dir = root.join("qwen");
    let voice_dir = root.join("voice");
    let updates_dir = root.join("updates");

    let llm_bytes = voice::dir_size_bytes(&qwen_dir);
    let voice_bytes = voice::dir_size_bytes(&voice_dir);
    let updates_bytes = voice::dir_size_bytes(&updates_dir);
    let total_managed_bytes = llm_bytes
        .saturating_add(voice_bytes)
        .saturating_add(updates_bytes);

    let mut folders = vec![
        ResourceFolderInfo {
            id: "root".into(),
            label: "Thư mục dữ liệu gốc".into(),
            path: clean_display_path(root),
            exists: root.is_dir(),
            size_bytes: total_managed_bytes,
        },
        ResourceFolderInfo {
            id: "llm".into(),
            label: "Model AI cục bộ".into(),
            path: clean_display_path(&qwen_dir),
            exists: qwen_dir.is_dir(),
            size_bytes: llm_bytes,
        },
        ResourceFolderInfo {
            id: "voice".into(),
            label: "Gói giọng nói & STT".into(),
            path: clean_display_path(&voice_dir),
            exists: voice_dir.is_dir(),
            size_bytes: voice_bytes,
        },
    ];
    if updates_dir.is_dir() && updates_bytes > 0 {
        folders.push(ResourceFolderInfo {
            id: "updates".into(),
            label: "Bản cập nhật đã tải".into(),
            path: clean_display_path(&updates_dir),
            exists: true,
            size_bytes: updates_bytes,
        });
    }

    let mut items = Vec::new();
    let has_llama_runtime = qwen_dir.join("runtime/llama-server.exe").is_file();
    let active_llm_id = local::resolve_model_id(&settings.local_model);
    let mut known_gguf = HashSet::new();
    let mut has_any_installed_llm = false;

    for spec in local::catalog() {
        known_gguf.insert(spec.gguf.to_ascii_lowercase());
        let file = qwen_dir.join(spec.gguf);
        if file.is_file() {
            has_any_installed_llm = true;
            items.push(DownloadedResourceItem {
                id: format!("llm_{}", spec.id),
                category: "llm_model".into(),
                name: spec.name.to_owned(),
                detail: format!("{} · {}", spec.family, spec.gguf),
                path: clean_display_path(&file),
                is_dir: false,
                size_bytes: file_size_or_zero(&file),
                active: has_llama_runtime && active_llm_id == spec.id,
                managed: true,
                removable: true,
                remove_kind: "llm_model".into(),
                remove_target: spec.id.to_owned(),
            });
        }
    }

    if let Ok(entries) = fs::read_dir(&qwen_dir) {
        let mut extra_ggufs = Vec::new();
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Some(fname) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = fname.to_ascii_lowercase();
            if lower.ends_with(".gguf") && !known_gguf.contains(&lower) {
                extra_ggufs.push((fname.to_owned(), p));
            }
        }
        extra_ggufs.sort_by(|a, b| a.0.cmp(&b.0));
        for (fname, p) in extra_ggufs {
            has_any_installed_llm = true;
            items.push(DownloadedResourceItem {
                id: format!("llm_file_{}", fname.to_ascii_lowercase()),
                category: "llm_model".into(),
                name: fname.clone(),
                detail: "Model GGUF tùy chỉnh trong thư mục cục bộ".into(),
                path: clean_display_path(&p),
                is_dir: false,
                size_bytes: file_size_or_zero(&p),
                active: false,
                managed: true,
                removable: true,
                remove_kind: "llm_file".into(),
                remove_target: fname,
            });
        }
    }

    let llama_runtime_dir = qwen_dir.join("runtime");
    if dir_has_any_file(&llama_runtime_dir) {
        items.push(DownloadedResourceItem {
            id: "llm_runtime".into(),
            category: "llm_runtime".into(),
            name: "llama.cpp Runtime (llama-server)".into(),
            detail: "Bộ thực thi AI cục bộ Vulkan / CPU".into(),
            path: clean_display_path(&llama_runtime_dir),
            is_dir: true,
            size_bytes: voice::dir_size_bytes(&llama_runtime_dir),
            active: has_any_installed_llm && llama_runtime_dir.join("llama-server.exe").is_file(),
            managed: true,
            removable: true,
            remove_kind: "llm_runtime".into(),
            remove_target: "runtime".into(),
        });
    }

    // Voice & STT items
    let pack = voice::load_pack(root);
    let voice_summary = voice::voice_pack_summary(root, &settings.voice);

    let vk_dir = voice_dir.join("whisper_vulkan");
    if dir_has_any_file(&vk_dir) {
        items.push(DownloadedResourceItem {
            id: "stt_runtime_vulkan".into(),
            category: "stt_runtime".into(),
            name: "Whisper Runtime GPU Vulkan".into(),
            detail: "whisper-server.exe · Tăng tốc GPU NVIDIA / AMD / Intel".into(),
            path: clean_display_path(&vk_dir),
            is_dir: true,
            size_bytes: voice::dir_size_bytes(&vk_dir),
            active: settings.voice.stt_backend != "cpu"
                && vk_dir.join("whisper-server.exe").is_file(),
            managed: true,
            removable: true,
            remove_kind: "voice_component".into(),
            remove_target: "whisper_vulkan_gpu".into(),
        });
    }

    let cpu_dir = voice_dir.join("whisper");
    if dir_has_any_file(&cpu_dir) {
        items.push(DownloadedResourceItem {
            id: "stt_runtime_cpu".into(),
            category: "stt_runtime".into(),
            name: "Whisper Runtime CPU".into(),
            detail: "whisper-server.exe · Chế độ CPU mặc định / dự phòng".into(),
            path: clean_display_path(&cpu_dir),
            is_dir: true,
            size_bytes: voice::dir_size_bytes(&cpu_dir),
            active: (settings.voice.stt_backend == "cpu" || !vk_dir.is_dir())
                && cpu_dir.join("whisper-server.exe").is_file(),
            managed: true,
            removable: true,
            remove_kind: "voice_cpu_runtime".into(),
            remove_target: "whisper".into(),
        });
    }

    if let Some(ref p) = pack {
        if p.whisper_server.is_file() && !p.whisper_server.starts_with(&voice_dir) {
            items.push(DownloadedResourceItem {
                id: "stt_runtime_external".into(),
                category: "stt_runtime".into(),
                name: "Whisper Runtime (Nguồn cục bộ nhập ngoài)".into(),
                detail: p
                    .whisper_server
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("whisper-server.exe")
                    .to_owned(),
                path: clean_display_path(&p.whisper_server),
                is_dir: false,
                size_bytes: file_size_or_zero(&p.whisper_server),
                active: !vk_dir.is_dir() && !cpu_dir.is_dir(),
                managed: false,
                removable: false,
                remove_kind: String::new(),
                remove_target: String::new(),
            });
        }
    }

    let managed_models_dir = voice_dir.join("models");
    let mut stt_scan_dirs = vec![(managed_models_dir.clone(), true)];
    if let Some(ext_dir) = pack.as_ref().and_then(|p| p.stt_model.parent()) {
        if dedup_path_key(ext_dir) != dedup_path_key(&managed_models_dir) {
            stt_scan_dirs.push((ext_dir.to_path_buf(), ext_dir.starts_with(&voice_dir)));
        }
    }
    let mut seen_stt_files = HashSet::new();
    let mut stt_found = Vec::new();
    for (dir, managed) in stt_scan_dirs {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Some(fname) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !fname.to_ascii_lowercase().ends_with(".bin") {
                continue;
            }
            let sz = file_size_or_zero(&p);
            if sz == 0 {
                continue;
            }
            let key = dedup_path_key(&p);
            if seen_stt_files.insert(key) {
                stt_found.push((fname.to_owned(), p, sz, managed));
            }
        }
    }
    stt_found.sort_by(|a, b| a.0.cmp(&b.0));
    for (fname, p, sz, managed) in stt_found {
        let (remove_kind, remove_target) = if !managed {
            (String::new(), String::new())
        } else if let Some(comp_id) = stt_component_id_for_file(&fname) {
            ("voice_component".to_owned(), comp_id.to_owned())
        } else {
            ("voice_stt_file".to_owned(), fname.clone())
        };
        items.push(DownloadedResourceItem {
            id: format!("stt_model_{}", fname.to_ascii_lowercase()),
            category: "stt_model".into(),
            name: friendly_stt_label(&fname),
            detail: if managed {
                fname.clone()
            } else {
                format!("{fname} · Từ thư mục nguồn ngoài")
            },
            path: clean_display_path(&p),
            is_dir: false,
            size_bytes: sz,
            active: !voice_summary.active_stt_model.is_empty()
                && voice_summary
                    .active_stt_model
                    .eq_ignore_ascii_case(&fname),
            managed,
            removable: managed,
            remove_kind,
            remove_target,
        });
    }

    // TTS models & runtimes
    let piper_dir = voice_dir.join("piper");
    let mut piper_model_bytes = 0u64;

    if let Some(vi_path) = voice::find_piper_standalone_model(root, "vi") {
        let managed = vi_path.starts_with(root);
        let json_path = PathBuf::from(format!("{}.json", vi_path.to_string_lossy()));
        let sz = file_size_or_zero(&vi_path).saturating_add(file_size_or_zero(&json_path));
        if vi_path.starts_with(&piper_dir) {
            piper_model_bytes = piper_model_bytes.saturating_add(sz);
        }
        let vieneu_active = voice_summary.vieneu_ready
            && settings.voice.voice_vi != "Piper (Nhẹ)"
            && matches!(settings.voice.tts_provider.as_str(), "auto" | "local_python");
        let active = settings.voice.tts_provider == "piper_standalone"
            || (settings.voice.tts_provider == "auto" && !vieneu_active);
        items.push(DownloadedResourceItem {
            id: "tts_piper_vi".into(),
            category: "tts".into(),
            name: "Giọng Việt Piper Standalone".into(),
            detail: "vi_VN-vais1000-medium.onnx (Giọng nữ)".into(),
            path: clean_display_path(&vi_path),
            is_dir: false,
            size_bytes: sz,
            active,
            managed,
            removable: managed,
            remove_kind: if managed {
                "voice_component".into()
            } else {
                String::new()
            },
            remove_target: if managed {
                "piper_vi_standalone".into()
            } else {
                String::new()
            },
        });
    }

    if let Some(en_path) = voice::find_piper_standalone_model(root, "en") {
        let managed = en_path.starts_with(root);
        let json_path = PathBuf::from(format!("{}.json", en_path.to_string_lossy()));
        let sz = file_size_or_zero(&en_path).saturating_add(file_size_or_zero(&json_path));
        if en_path.starts_with(&piper_dir) {
            piper_model_bytes = piper_model_bytes.saturating_add(sz);
        }
        items.push(DownloadedResourceItem {
            id: "tts_piper_en".into(),
            category: "tts".into(),
            name: "Giọng Anh Piper Standalone".into(),
            detail: "en_US-lessac-medium.onnx".into(),
            path: clean_display_path(&en_path),
            is_dir: false,
            size_bytes: sz,
            active: settings.voice.voice_en == "Piper English",
            managed,
            removable: managed,
            remove_kind: if managed {
                "voice_component".into()
            } else {
                String::new()
            },
            remove_target: if managed {
                "piper_en_standalone".into()
            } else {
                String::new()
            },
        });
    }

    if piper_dir.join("piper.exe").is_file() {
        let rt_bytes = voice::dir_size_bytes(&piper_dir).saturating_sub(piper_model_bytes);
        items.push(DownloadedResourceItem {
            id: "tts_piper_runtime".into(),
            category: "tts".into(),
            name: "Piper Standalone Runtime (piper.exe + espeak-ng)".into(),
            detail: "Bộ tổng hợp giọng nói ngoại tuyến không cần Python".into(),
            path: clean_display_path(&piper_dir),
            is_dir: true,
            size_bytes: rt_bytes,
            active: voice_summary.piper_vi_ready || voice_summary.piper_en_ready,
            managed: true,
            removable: true,
            remove_kind: "piper_runtime".into(),
            remove_target: "piper".into(),
        });
    }

    if let Some((py_exe, _)) = voice::resolve_oww_python(root) {
        let managed = voice::is_managed_python_onnx_ready(root);
        items.push(DownloadedResourceItem {
            id: "runtime_python_onnx".into(),
            category: "voice_runtime".into(),
            name: "Python 3.12 + ONNX Runtime (numpy)".into(),
            detail: if managed {
                "Nền tảng dùng chung cho VieNeu-TTS & openWakeWord".into()
            } else {
                "Nguồn Python cục bộ ngoài".into()
            },
            path: if managed {
                clean_display_path(&voice_dir.join("python"))
            } else {
                clean_display_path(&py_exe)
            },
            is_dir: managed,
            size_bytes: if managed {
                voice::managed_python_onnx_bytes(root)
            } else {
                0
            },
            active: voice_summary.vieneu_ready || voice_summary.oww_runnable,
            managed,
            removable: managed,
            remove_kind: if managed {
                "voice_component".into()
            } else {
                String::new()
            },
            remove_target: if managed {
                "python_onnx_runtime".into()
            } else {
                String::new()
            },
        });
    }

    if let Some(rt) = voice::discover_vieneu_runtime(root) {
        if rt.has_vieneu() {
            if let Some(onnx_dir) = rt.vieneu_onnx_dir {
                let managed = voice::is_managed_vieneu_ready(root);
                let active = settings.voice.voice_vi != "Piper (Nhẹ)"
                    && matches!(settings.voice.tts_provider.as_str(), "auto" | "local_python");
                items.push(DownloadedResourceItem {
                    id: "tts_vieneu_python".into(),
                    category: "tts".into(),
                    name: "VieNeu-TTS v3 Turbo (5 giọng Việt)".into(),
                    detail: if managed {
                        "Python 3.12 + thư viện + model ONNX (Hải Đăng, Thiện Minh, Trúc Ly, Mai Anh, Thùy Dung)".into()
                    } else {
                        "Nguồn Python cục bộ phát hiện từ thư mục ngoài".into()
                    },
                    path: if managed {
                        clean_display_path(&voice_dir.join("vieneu"))
                    } else {
                        clean_display_path(&onnx_dir)
                    },
                    is_dir: true,
                    size_bytes: if managed {
                        voice::managed_vieneu_bytes(root)
                    } else {
                        voice::dir_size_bytes(&onnx_dir)
                    },
                    active,
                    managed,
                    removable: managed,
                    remove_kind: if managed {
                        "voice_component".into()
                    } else {
                        String::new()
                    },
                    remove_target: if managed {
                        "vieneu_python".into()
                    } else {
                        String::new()
                    },
                });
            }
        }
    }

    // Wake Word ONNX
    if let Some(oww_dir) = voice::resolve_oww_dir(root) {
        let managed = oww_dir.starts_with(root);
        items.push(DownloadedResourceItem {
            id: "wake_openwakeword".into(),
            category: "wake".into(),
            name: "openWakeWord ONNX (Hey Jarvis)".into(),
            detail: if managed {
                "3 tệp mô hình nhận diện từ đánh thức".into()
            } else {
                "3 tệp mô hình từ thư mục nguồn ngoài".into()
            },
            path: clean_display_path(&oww_dir),
            is_dir: true,
            size_bytes: voice::dir_size_bytes(&oww_dir),
            active: settings.voice.wake_word
                && voice_summary.oww_runnable
                && settings.voice.wake_engine != "whisper",
            managed,
            removable: managed,
            remove_kind: if managed {
                "voice_component".into()
            } else {
                String::new()
            },
            remove_target: if managed {
                "openwakeword".into()
            } else {
                String::new()
            },
        });
    }

    // Downloaded update installers
    if let Ok(entries) = fs::read_dir(&updates_dir) {
        let mut updates = Vec::new();
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Some(fname) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if fname.to_ascii_lowercase().ends_with(".exe") {
                updates.push((fname.to_owned(), p));
            }
        }
        updates.sort_by(|a, b| a.0.cmp(&b.0));
        for (fname, p) in updates {
            items.push(DownloadedResourceItem {
                id: format!("update_{}", fname.to_ascii_lowercase()),
                category: "update".into(),
                name: fname.clone(),
                detail: "Bộ cài cập nhật Jarvis đã tải".into(),
                path: clean_display_path(&p),
                is_dir: false,
                size_bytes: file_size_or_zero(&p),
                active: false,
                managed: true,
                removable: true,
                remove_kind: "update_file".into(),
                remove_target: fname,
            });
        }
    }

    let total_items = items.len();
    DownloadedResourcesOverview {
        root_dir: clean_display_path(root),
        total_managed_bytes,
        total_items,
        folders,
        items,
    }
}

pub fn validate_reveal_path(
    root: &Path,
    settings: &Settings,
    raw_path: &str,
) -> Outcome<(PathBuf, bool)> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty()
        || trimmed.contains('\0')
        || trimmed.contains('"')
        || trimmed.chars().any(char::is_control)
    {
        return Err("Đường dẫn không hợp lệ.".into());
    }

    // Convenience: if caller asks to open one of the 3 core Jarvis folders before any download,
    // ensure the directory exists so Explorer opens it cleanly instead of failing.
    let cleaned_req = clean_display_path(Path::new(trimmed));
    for core_dir in [root.to_path_buf(), root.join("qwen"), root.join("voice")] {
        if clean_display_path(&core_dir).eq_ignore_ascii_case(&cleaned_req) && !core_dir.exists() {
            fs::create_dir_all(&core_dir)
                .map_err(|e| format!("Không thể tạo thư mục dữ liệu: {e}"))?;
            break;
        }
    }

    let canonical_root = fs::canonicalize(root)
        .map_err(|_| "Không tìm thấy thư mục dữ liệu Jarvis trên ổ đĩa.".to_owned())?;
    let target = fs::canonicalize(Path::new(trimmed))
        .map_err(|_| "Không tìm thấy tệp hoặc thư mục trên ổ đĩa.".to_owned())?;

    if target.starts_with(&canonical_root) {
        return Ok((target.clone(), target.is_dir()));
    }

    let overview = collect_downloaded_resources(root, settings);
    for item in overview.items {
        if let Ok(item_canon) = fs::canonicalize(Path::new(&item.path)) {
            if target == item_canon || target.starts_with(&item_canon) {
                return Ok((target.clone(), target.is_dir()));
            }
        }
    }

    Err("Đường dẫn không thuộc phạm vi tài nguyên của Jarvis.".into())
}

pub fn open_in_explorer(root: &Path, settings: &Settings, raw_path: &str) -> Outcome<()> {
    let (canonical, is_dir) = validate_reveal_path(root, settings, raw_path)?;
    let clean = clean_display_path(&canonical);
    if clean.contains('"') || clean.chars().any(char::is_control) {
        return Err("Đường dẫn chứa ký tự không hợp lệ.".into());
    }
    let mut cmd = Command::new("explorer.exe");
    if is_dir {
        cmd.arg(&clean);
    } else {
        cmd.raw_arg(format!("/select,\"{clean}\""));
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Không thể mở Windows Explorer: {e}"))?;
    Ok(())
}

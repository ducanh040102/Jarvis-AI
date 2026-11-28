use crate::chat::Outcome;
use regex::RegexBuilder;
use serde_json::{json, Value};
use std::{
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
    process::Stdio,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use tokio::{io::AsyncReadExt, process::Command};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_READ_BYTES: usize = 64 * 1024;
const MAX_WRITE_BYTES: usize = 512 * 1024;
const MAX_CMD_OUTPUT_CHARS: usize = 16_000;

fn clean_display_path(p: &Path) -> String {
    let raw = p.to_string_lossy();
    raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_owned()
}

fn canonical_roots(folders: &[PathBuf]) -> Outcome<Vec<PathBuf>> {
    if folders.is_empty() {
        return Err(
            "Workspace hiện tại chưa được cấp quyền thư mục nào. Hãy vào Cài đặt → Thư mục và skills → Cấp quyền thư mục trước."
                .into(),
        );
    }
    let mut roots = Vec::new();
    for f in folders {
        if let Ok(c) = f.canonicalize() {
            roots.push(c);
        }
    }
    if roots.is_empty() {
        return Err("Các thư mục được cấp quyền trong Workspace hiện không tồn tại.".into());
    }
    Ok(roots)
}

fn is_under_any_root(candidate: &Path, roots: &[PathBuf]) -> bool {
    let cand_clean = clean_display_path(candidate).to_lowercase();
    roots.iter().any(|root| {
        if candidate.starts_with(root) {
            return true;
        }
        let mut root_clean = clean_display_path(root).to_lowercase();
        if cand_clean == root_clean {
            return true;
        }
        if !root_clean.ends_with('\\') {
            root_clean.push('\\');
        }
        cand_clean.starts_with(&root_clean)
    })
}

/// Resolves a user/LLM-supplied path strictly within `folders`.
/// When `must_exist` is false (e.g., `write_file` creating a new file or nested subdirectories),
/// walks up to the deepest existing ancestor, canonicalizes it, rejects any `..` in the new tail,
/// and verifies the final target resides inside an allowed Workspace folder.
pub fn resolve_workspace_path(
    folders: &[PathBuf],
    raw_path: &str,
    must_exist: bool,
) -> Outcome<PathBuf> {
    let roots = canonical_roots(folders)?;
    let trimmed = raw_path.trim();
    if trimmed.is_empty() || trimmed == "." {
        return Ok(roots[0].clone());
    }

    let input_path = PathBuf::from(trimmed);
    let candidate = if input_path.is_absolute() {
        input_path
    } else {
        // If relative path starts with the folder name of one of the allowed roots, anchor nicely
        let first_seg = input_path
            .components()
            .next()
            .and_then(|c| match c {
                Component::Normal(s) => s.to_str(),
                _ => None,
            })
            .unwrap_or("");
        if let Some(matched_root) = roots.iter().find(|r| {
            r.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case(first_seg))
        }) {
            let tail: PathBuf = input_path.components().skip(1).collect();
            if tail.as_os_str().is_empty() {
                matched_root.clone()
            } else {
                matched_root.join(tail)
            }
        } else {
            roots[0].join(input_path)
        }
    };

    if must_exist {
        let canon = candidate
            .canonicalize()
            .map_err(|_| format!("Không tìm thấy đường dẫn '{trimmed}'."))?;
        if !is_under_any_root(&canon, &roots) {
            return Err(format!(
                "Từ chối truy cập: đường dẫn '{trimmed}' nằm ngoài các thư mục được cấp quyền của Workspace."
            ));
        }
        return Ok(canon);
    }

    if let Ok(canon) = candidate.canonicalize() {
        if !is_under_any_root(&canon, &roots) {
            return Err(format!(
                "Từ chối truy cập: đường dẫn '{trimmed}' nằm ngoài các thư mục được cấp quyền của Workspace."
            ));
        }
        return Ok(canon);
    }

    // Non-existent file/subdir: find deepest existing ancestor
    let mut existing = candidate.as_path();
    let mut tail_parts: Vec<std::ffi::OsString> = Vec::new();
    loop {
        if existing.exists() {
            break;
        }
        let Some(name) = existing.file_name() else {
            return Err(format!("Đường dẫn '{trimmed}' không hợp lệ."));
        };
        if name == ".." || name == "." {
            return Err("Không cho phép dùng '..' vượt ra ngoài thư mục cấp quyền.".into());
        }
        tail_parts.push(name.to_os_string());
        let Some(parent) = existing.parent() else {
            return Err(format!("Đường dẫn '{trimmed}' không hợp lệ."));
        };
        existing = parent;
    }

    let mut resolved = existing
        .canonicalize()
        .map_err(|_| format!("Không xác minh được thư mục cha của '{trimmed}'."))?;
    if !is_under_any_root(&resolved, &roots) {
        return Err(format!(
            "Từ chối truy cập: thư mục đích của '{trimmed}' nằm ngoài phạm vi cấp quyền của Workspace."
        ));
    }
    for part in tail_parts.into_iter().rev() {
        resolved.push(part);
    }
    if !is_under_any_root(&resolved, &roots) {
        return Err("Đường dẫn đích nằm ngoài thư mục cấp quyền.".into());
    }
    Ok(resolved)
}

fn is_ignored_dev_dir(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        ".git"
            | "node_modules"
            | "target"
            | ".venv"
            | "venv"
            | "__pycache__"
            | ".mypy_cache"
            | ".ruff_cache"
            | ".pytest_cache"
            | ".next"
            | ".nuxt"
            | "dist"
            | "build"
    )
}

// ── 1. list_dir ──────────────────────────────────────────────────────────────

pub fn list_dir(folders: &[PathBuf], raw_path: Option<&str>, max_depth: usize) -> Outcome<Value> {
    let root = resolve_workspace_path(folders, raw_path.unwrap_or("."), true)?;
    if !root.is_dir() {
        return Err("Đường dẫn yêu cầu không phải là thư mục.".into());
    }
    let depth_limit = max_depth.clamp(1, 5);
    let mut entries_out = Vec::new();
    let mut truncated = false;
    const MAX_ENTRIES: usize = 300;

    fn walk(
        base: &Path,
        dir: &Path,
        depth: usize,
        limit: usize,
        out: &mut Vec<Value>,
        truncated: &mut bool,
    ) {
        if out.len() >= MAX_ENTRIES {
            *truncated = true;
            return;
        }
        let Ok(read) = fs::read_dir(dir) else {
            return;
        };
        let mut items: Vec<_> = read.flatten().collect();
        items.sort_by_key(|e| e.file_name());
        for entry in items {
            if out.len() >= MAX_ENTRIES {
                *truncated = true;
                return;
            }
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            let fname = entry.file_name().to_string_lossy().into_owned();
            if meta.is_dir() && is_ignored_dev_dir(&fname) {
                continue;
            }
            let rel = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            if meta.is_dir() {
                out.push(json!({
                    "path": format!("{rel}/"),
                    "type": "dir",
                }));
                if depth < limit {
                    walk(base, &path, depth + 1, limit, out, truncated);
                }
            } else if meta.is_file() {
                out.push(json!({
                    "path": rel,
                    "type": "file",
                    "bytes": meta.len(),
                }));
            }
        }
    }

    walk(&root, &root, 1, depth_limit, &mut entries_out, &mut truncated);
    Ok(json!({
        "directory": clean_display_path(&root),
        "count": entries_out.len(),
        "truncated": truncated,
        "entries": entries_out,
    }))
}

// ── 2. read_file ─────────────────────────────────────────────────────────────

pub fn read_file_lines(
    folders: &[PathBuf],
    raw_path: &str,
    start_line: Option<usize>,
    end_line: Option<usize>,
) -> Outcome<Value> {
    let path = resolve_workspace_path(folders, raw_path, true)?;
    let meta = fs::metadata(&path).map_err(|e| format!("Không đọc được tệp: {e}"))?;
    if !meta.is_file() {
        return Err("Đường dẫn không phải là tệp thông thường.".into());
    }
    if meta.len() > 8 * 1024 * 1024 {
        return Err("Tệp vượt quá 8 MB, hãy dùng search_files hoặc run_command để lọc.".into());
    }
    let mut file = fs::File::open(&path).map_err(|e| format!("Không mở được tệp: {e}"))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|e| format!("Lỗi đọc tệp: {e}"))?;
    if bytes.iter().take(8192).any(|&b| b == 0) {
        return Err("Đây là tệp nhị phân (binary), không thể đọc như văn bản.".into());
    }
    let text = String::from_utf8_lossy(&bytes);
    let all_lines: Vec<&str> = text.lines().collect();
    let total_lines = all_lines.len();
    let s = start_line.unwrap_or(1).max(1);
    let default_end = s.saturating_add(299);
    let e = end_line
        .unwrap_or(default_end)
        .max(s)
        .min(s.saturating_add(499))
        .min(total_lines.max(1));

    let mut out_buf = String::new();
    let mut byte_truncated = false;
    if total_lines > 0 && s <= total_lines {
        for (idx, line) in all_lines[(s - 1)..e.min(total_lines)].iter().enumerate() {
            let line_no = s + idx;
            let formatted = format!("{line_no:>4}: {line}\n");
            if out_buf.len() + formatted.len() > MAX_READ_BYTES {
                byte_truncated = true;
                break;
            }
            out_buf.push_str(&formatted);
        }
    }

    Ok(json!({
        "path": clean_display_path(&path),
        "total_lines": total_lines,
        "start_line": s,
        "end_line": e.min(total_lines),
        "truncated": byte_truncated || e < total_lines,
        "content": out_buf,
    }))
}

// ── 3. write_file ────────────────────────────────────────────────────────────

pub fn write_file_content(
    folders: &[PathBuf],
    raw_path: &str,
    content: &str,
    overwrite: bool,
) -> Outcome<Value> {
    if content.len() > MAX_WRITE_BYTES {
        return Err("Nội dung ghi vượt quá giới hạn an toàn 512 KB.".into());
    }
    let path = resolve_workspace_path(folders, raw_path, false)?;
    if path.exists() && !overwrite {
        return Err("Tệp đã tồn tại và tham số overwrite đang đặt là false.".into());
    }
    if path.is_dir() {
        return Err("Đường dẫn đích đang là một thư mục, không thể ghi đè thành tệp.".into());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Không tạo được thư mục cha: {e}"))?;
    }
    fs::write(&path, content.as_bytes()).map_err(|e| format!("Không ghi được tệp: {e}"))?;
    let clean = clean_display_path(&path);
    Ok(json!({
        "path": clean,
        "bytes_written": content.len(),
        "lines": content.lines().count(),
        "status": "written",
    }))
}

// ── 4. edit_file ─────────────────────────────────────────────────────────────

pub fn edit_file_content(
    folders: &[PathBuf],
    raw_path: &str,
    target: &str,
    replacement: &str,
    replace_all: bool,
) -> Outcome<Value> {
    if target.is_empty() {
        return Err("Chuỗi target cần thay thế không được để trống.".into());
    }
    let path = resolve_workspace_path(folders, raw_path, true)?;
    let original = fs::read_to_string(&path)
        .map_err(|_| "Không đọc được tệp UTF-8 để chỉnh sửa.".to_owned())?;

    let uses_crlf = original.contains("\r\n");
    let (updated, count) = if original.contains(target) {
        let matches = original.matches(target).count();
        if matches > 1 && !replace_all {
            return Err(format!(
                "Đoạn văn bản target xuất hiện {matches} lần trong tệp. Hãy truyền thêm ngữ cảnh dòng xung quanh hoặc đặt replace_all=true."
            ));
        }
        let next = if replace_all {
            original.replace(target, replacement)
        } else {
            original.replacen(target, replacement, 1)
        };
        (next, matches)
    } else {
        // Fallback: normalize CRLF <-> LF so Windows line endings don't cause false misses
        let norm_orig = original.replace("\r\n", "\n");
        let norm_target = target.replace("\r\n", "\n");
        let norm_repl = replacement.replace("\r\n", "\n");
        let matches = norm_orig.matches(&norm_target).count();
        if matches == 0 {
            return Err(
                "Không tìm thấy đoạn văn bản target khớp chính xác trong tệp. Hãy dùng read_file kiểm tra lại."
                    .into(),
            );
        }
        if matches > 1 && !replace_all {
            return Err(format!(
                "Đoạn văn bản target xuất hiện {matches} lần trong tệp. Hãy truyền thêm ngữ cảnh dòng xung quanh hoặc đặt replace_all=true."
            ));
        }
        let next_lf = if replace_all {
            norm_orig.replace(&norm_target, &norm_repl)
        } else {
            norm_orig.replacen(&norm_target, &norm_repl, 1)
        };
        let restored = if uses_crlf {
            next_lf.replace('\n', "\r\n")
        } else {
            next_lf
        };
        (restored, matches)
    };

    if updated.len() > MAX_WRITE_BYTES * 4 {
        return Err("Kích thước tệp sau chỉnh sửa vượt quá giới hạn an toàn.".into());
    }
    fs::write(&path, updated.as_bytes()).map_err(|e| format!("Không lưu được tệp đã sửa: {e}"))?;
    Ok(json!({
        "path": clean_display_path(&path),
        "replacements": if replace_all { count } else { 1 },
        "status": "edited",
    }))
}

// ── 5. search_files ──────────────────────────────────────────────────────────

pub fn search_files(
    folders: &[PathBuf],
    query: &str,
    raw_path: Option<&str>,
    is_regex: bool,
    case_sensitive: bool,
    file_pattern: Option<&str>,
    max_results: usize,
) -> Outcome<Value> {
    let q = query.trim();
    if q.is_empty() {
        return Err("Từ khóa tìm kiếm (query) không được để trống.".into());
    }
    let search_roots = if let Some(p) = raw_path.filter(|s| !s.trim().is_empty()) {
        vec![resolve_workspace_path(folders, p, true)?]
    } else {
        canonical_roots(folders)?
    };
    let cap = max_results.clamp(1, 100);
    let compiled_re = if is_regex {
        Some(
            RegexBuilder::new(q)
                .case_insensitive(!case_sensitive)
                .size_limit(2 * 1024 * 1024)
                .build()
                .map_err(|e| format!("Biểu thức regex không hợp lệ: {e}"))?,
        )
    } else {
        None
    };
    let lowered_q = q.to_lowercase();
    let pat_clean = file_pattern
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_start_matches('*').to_ascii_lowercase());

    let mut matches = Vec::new();
    let mut files_scanned = 0usize;
    let mut truncated = false;

    for root in &search_roots {
        let mut stack = vec![root.clone()];
        while let Some(curr) = stack.pop() {
            if matches.len() >= cap {
                truncated = true;
                break;
            }
            if curr.is_file() {
                scan_single_file(
                    root,
                    &curr,
                    q,
                    &lowered_q,
                    case_sensitive,
                    compiled_re.as_ref(),
                    pat_clean.as_deref(),
                    cap,
                    &mut files_scanned,
                    &mut matches,
                    &mut truncated,
                );
                continue;
            }
            let Ok(entries) = fs::read_dir(&curr) else {
                continue;
            };
            for entry in entries.flatten() {
                if matches.len() >= cap {
                    truncated = true;
                    break;
                }
                let p = entry.path();
                let Ok(meta) = fs::symlink_metadata(&p) else {
                    continue;
                };
                if meta.is_dir() {
                    let dname = entry.file_name().to_string_lossy().into_owned();
                    if !is_ignored_dev_dir(&dname) {
                        stack.push(p);
                    }
                } else if meta.is_file() && meta.len() <= 2 * 1024 * 1024 {
                    scan_single_file(
                        root,
                        &p,
                        q,
                        &lowered_q,
                        case_sensitive,
                        compiled_re.as_ref(),
                        pat_clean.as_deref(),
                        cap,
                        &mut files_scanned,
                        &mut matches,
                        &mut truncated,
                    );
                }
            }
        }
    }

    Ok(json!({
        "query": q,
        "files_scanned": files_scanned,
        "count": matches.len(),
        "truncated": truncated,
        "matches": matches,
    }))
}

#[allow(clippy::too_many_arguments)]
fn scan_single_file(
    base: &Path,
    file_path: &Path,
    raw_q: &str,
    lowered_q: &str,
    case_sensitive: bool,
    re: Option<&regex::Regex>,
    pat_suffix: Option<&str>,
    cap: usize,
    files_scanned: &mut usize,
    matches: &mut Vec<Value>,
    truncated: &mut bool,
) {
    if let Some(suf) = pat_suffix {
        let name_lower = file_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !name_lower.ends_with(suf) && !name_lower.contains(suf) {
            return;
        }
    }
    let Ok(bytes) = fs::read(file_path) else {
        return;
    };
    if bytes.iter().take(2048).any(|&b| b == 0) {
        return;
    }
    let Ok(content) = std::str::from_utf8(&bytes) else {
        return;
    };
    *files_scanned += 1;
    let disp = if base.is_dir() {
        file_path
            .strip_prefix(base)
            .unwrap_or(file_path)
            .to_string_lossy()
            .replace('\\', "/")
    } else {
        clean_display_path(file_path)
    };

    for (idx, line) in content.lines().enumerate() {
        let hit = if let Some(r) = re {
            r.is_match(line)
        } else if case_sensitive {
            line.contains(raw_q)
        } else {
            line.to_lowercase().contains(lowered_q)
        };
        if hit {
            let preview: String = line.trim().chars().take(240).collect();
            matches.push(json!({
                "file": disp,
                "line": idx + 1,
                "text": preview,
            }));
            if matches.len() >= cap {
                *truncated = true;
                return;
            }
        }
    }
}

// ── 6. run_command + Destructive Command Blocklist ───────────────────────────

/// Hard blocklist preventing system-level destruction or deleting paths outside granted folders.
pub fn validate_command_safety(command: &str, allowed_folders: &[PathBuf]) -> Outcome<()> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Err("Câu lệnh trống.".into());
    }
    if trimmed.len() > 8_000 {
        return Err("Câu lệnh vượt quá độ dài cho phép (8.000 ký tự).".into());
    }

    let lower = trimmed
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();

    const HARD_BLOCKED_PATTERNS: &[(&str, &str)] = &[
        ("diskpart", "diskpart (can thiệp phân vùng ổ đĩa)"),
        ("bcdedit", "bcdedit (sửa cấu hình khởi động Windows)"),
        ("bootrec", "bootrec (sửa MBR/boot sector)"),
        ("mbr2gpt", "mbr2gpt (chuyển đổi bảng phân vùng)"),
        ("cipher /w", "cipher /w (ghi đè xóa trắng ổ đĩa)"),
        ("cipher -w", "cipher -w (ghi đè xóa trắng ổ đĩa)"),
        ("vssadmin delete", "vssadmin delete (xóa bản sao lưu hệ thống)"),
        ("wbadmin delete", "wbadmin delete (xóa sao lưu Windows)"),
        ("wmic shadowcopy delete", "xóa Volume Shadow Copy"),
        ("stop-computer", "Stop-Computer (tắt máy tính)"),
        ("restart-computer", "Restart-Computer (khởi động lại máy)"),
        ("clear-disk", "Clear-Disk (xóa ổ đĩa)"),
        ("initialize-disk", "Initialize-Disk (khởi tạo lại ổ đĩa)"),
        ("format-volume", "Format-Volume (định dạng phân vùng)"),
        ("remove-partition", "Remove-Partition (xóa phân vùng)"),
        ("reg delete hklm", "xóa nhánh Registry hệ thống HKLM"),
        ("reg delete hkcr", "xóa nhánh Registry hệ thống HKCR"),
        ("reg.exe delete hklm", "xóa nhánh Registry hệ thống HKLM"),
        (":(){ :|:& };:", "fork bomb"),
    ];

    for (pat, reason) in HARD_BLOCKED_PATTERNS {
        if lower.contains(pat) {
            return Err(format!("Đã chặn lệnh nguy hiểm cấp hệ thống: {reason}."));
        }
    }

    // Check standalone dangerous commands at token boundaries (format, shutdown, logoff)
    let tokens: Vec<&str> = lower
        .split(|c: char| {
            c.is_whitespace() || matches!(c, ';' | '|' | '&' | '(' | ')' | '{' | '}')
        })
        .filter(|s| !s.is_empty())
        .collect();

    for (i, &tok) in tokens.iter().enumerate() {
        let base = tok.strip_suffix(".exe").or_else(|| tok.strip_suffix(".com")).unwrap_or(tok);
        if matches!(base, "shutdown" | "logoff") {
            return Err(format!("Đã chặn lệnh tắt máy / đăng xuất hệ thống ({tok})."));
        }
        if base == "format" {
            // Distinguish `format C:` from `cargo fmt` or PowerShell `Format-Table` / `Format-List`
            if let Some(next) = tokens.get(i + 1) {
                if next.ends_with(':') || next.starts_with('/') {
                    return Err("Đã chặn lệnh format ổ đĩa.".into());
                }
            }
        }
    }

    // Protect critical system paths and paths outside workspace from deletion commands
    let has_delete_verb = tokens.iter().any(|&t| {
        let b = t.strip_suffix(".exe").unwrap_or(t);
        matches!(
            b,
            "rm" | "del"
                | "erase"
                | "rd"
                | "rmdir"
                | "remove-item"
                | "ri"
                | "clear-content"
                | "clc"
        )
    });

    if has_delete_verb {
        const PROTECTED_TARGETS: &[&str] = &[
            r"c:\windows",
            r"c:/windows",
            "system32",
            "syswow64",
            "%systemroot%",
            "$env:windir",
            "$env:systemroot",
            r"c:\program files",
            r"c:/program files",
            r"c:\users ",
            r"c:\*",
            r"c:/*",
            r"d:\*",
            r"d:/*",
        ];
        for bad in PROTECTED_TARGETS {
            if lower.contains(bad) {
                return Err(
                    "Đã chặn lệnh xóa nhắm vào thư mục hệ thống Windows hoặc gốc ổ đĩa.".into(),
                );
            }
        }
        // Block bare root drive deletion like `rm -rf /`, `rm -rf C:\`, `Remove-Item C:\`
        for &tok in &tokens {
            let unquoted = tok.trim_matches(|c| c == '"' || c == '\'');
            if unquoted == "/" || unquoted == "\\" || unquoted == "~" {
                return Err("Đã chặn lệnh xóa thư mục gốc.".into());
            }
            if unquoted.len() <= 3
                && unquoted.as_bytes().get(1) == Some(&b':')
                && unquoted
                    .as_bytes()
                    .get(2)
                    .is_none_or(|&c| c == b'\\' || c == b'/')
            {
                return Err(format!("Đã chặn lệnh xóa thẳng vào ổ đĩa gốc '{unquoted}'."));
            }
        }

        // Check any explicit absolute Windows drive path in a delete command against allowed_folders
        if let Ok(roots) = canonical_roots(allowed_folders) {
            for raw_tok in extract_windows_paths(trimmed) {
                let p = PathBuf::from(&raw_tok);
                if p.is_absolute() {
                    let check_ok = if let Ok(canon) = p.canonicalize() {
                        is_under_any_root(&canon, &roots)
                    } else {
                        is_under_any_root(&p, &roots)
                    };
                    if !check_ok {
                        return Err(format!(
                            "Đã chặn lệnh xóa đường dẫn ngoài phạm vi cấp quyền của Workspace: '{raw_tok}'."
                        ));
                    }
                }
            }
        }
    }

    Ok(())
}

fn extract_windows_paths(cmd: &str) -> Vec<String> {
    let mut found = Vec::new();
    let chars: Vec<char> = cmd.chars().collect();
    let mut i = 0;
    while i + 2 < chars.len() {
        if chars[i].is_ascii_alphabetic()
            && chars[i + 1] == ':'
            && (chars[i + 2] == '\\' || chars[i + 2] == '/')
            && (i == 0 || !chars[i - 1].is_ascii_alphanumeric())
        {
            let in_double = i > 0 && chars[i - 1] == '"';
            let in_single = i > 0 && chars[i - 1] == '\'';
            let start = i;
            i += 3;
            while i < chars.len() {
                let c = chars[i];
                if (in_double && c == '"')
                    || (in_single && c == '\'')
                    || (!in_double
                        && !in_single
                        && (c.is_whitespace() || matches!(c, ';' | '|' | '&' | '"' | '\'' | ')')))
                {
                    break;
                }
                i += 1;
            }
            let extracted: String = chars[start..i].iter().collect();
            found.push(extracted);
        } else {
            i += 1;
        }
    }
    found
}

fn truncate_middle(text: &str, max_chars: usize) -> (String, bool) {
    let total = text.chars().count();
    if total <= max_chars {
        return (text.to_owned(), false);
    }
    let head_len = max_chars * 2 / 5;
    let tail_len = max_chars * 2 / 5;
    let head: String = text.chars().take(head_len).collect();
    let tail: String = text
        .chars()
        .rev()
        .take(tail_len)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    (
        format!(
            "{head}\n\n... [Đã rút gọn {} ký tự ở giữa] ...\n\n{tail}",
            total.saturating_sub(head_len + tail_len)
        ),
        true,
    )
}

fn kill_process_tree(pid: u32) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("taskkill.exe")
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

pub async fn run_command(
    folders: &[PathBuf],
    command: &str,
    raw_cwd: Option<&str>,
    timeout_secs: Option<u64>,
    cancel_flag: &AtomicBool,
) -> Outcome<Value> {
    let cwd = resolve_workspace_path(folders, raw_cwd.unwrap_or("."), true)?;
    if !cwd.is_dir() {
        return Err("Thư mục làm việc (cwd) không hợp lệ.".into());
    }
    let clean_cwd = PathBuf::from(clean_display_path(&cwd));
    validate_command_safety(command, folders)?;

    let timeout = Duration::from_secs(timeout_secs.unwrap_or(60).clamp(1, 300));
    let started = Instant::now();
    let wrapped_cmd = format!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; {command}"
    );

    let mut child = Command::new("powershell.exe")
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &wrapped_cmd,
        ])
        .current_dir(&clean_cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Không khởi chạy được PowerShell: {e}"))?;

    let pid = child.id();
    let mut stdout_pipe = child.stdout.take().unwrap();
    let mut stderr_pipe = child.stderr.take().unwrap();

    let out_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        let _ = (&mut stdout_pipe).take(512 * 1024).read_to_end(&mut buf).await;
        String::from_utf8_lossy(&buf).into_owned()
    });
    let err_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        let _ = (&mut stderr_pipe).take(512 * 1024).read_to_end(&mut buf).await;
        String::from_utf8_lossy(&buf).into_owned()
    });

    let deadline = started + timeout;
    let status = loop {
        if cancel_flag.load(Ordering::SeqCst) {
            if let Some(p) = pid {
                kill_process_tree(p);
            }
            let _ = child.kill().await;
            return Err("Đã dừng khẩn cấp câu lệnh đang chạy theo yêu cầu người dùng.".into());
        }
        if Instant::now() >= deadline {
            if let Some(p) = pid {
                kill_process_tree(p);
            }
            let _ = child.kill().await;
            return Err(format!(
                "Câu lệnh vượt quá thời gian chờ {} giây và đã được tự động ngắt.",
                timeout.as_secs()
            ));
        }
        match tokio::time::timeout(Duration::from_millis(100), child.wait()).await {
            Ok(res) => break res.map_err(|e| format!("Lỗi chờ tiến trình: {e}"))?,
            Err(_) => continue,
        }
    };

    let raw_stdout = out_task.await.unwrap_or_default();
    let raw_stderr = err_task.await.unwrap_or_default();
    let (stdout, out_trunc) = truncate_middle(&raw_stdout, MAX_CMD_OUTPUT_CHARS);
    let (stderr, err_trunc) = truncate_middle(&raw_stderr, MAX_CMD_OUTPUT_CHARS / 2);

    Ok(json!({
        "cwd": clean_display_path(&cwd),
        "exit_code": status.code().unwrap_or(-1),
        "duration_ms": started.elapsed().as_millis() as u64,
        "truncated": out_trunc || err_trunc,
        "stdout": stdout,
        "stderr": stderr,
    }))
}

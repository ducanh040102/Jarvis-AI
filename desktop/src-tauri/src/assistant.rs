use crate::{chat::Outcome, read_json, write_json};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use sysinfo::{Disks, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use windows::{
    core::GUID,
    Win32::{
        Foundation::{HANDLE, HGLOBAL, RECT},
        Graphics::{
            Dxgi::{
                CreateDXGIFactory1, IDXGIAdapter3, IDXGIFactory1,
                DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO,
            },
            Gdi::{
                BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
                HBITMAP, ReleaseDC, SelectObject, SRCCOPY,
            },
        },
        System::{
            DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard},
            Memory::{GlobalLock, GlobalUnlock},
            SystemInformation::GetLocalTime,
        },
        UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect, GetWindowTextW},
    },
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CF_UNICODETEXT: u32 = 13;

// ── Usage & Cost Tracking (Mốc 4+) ───────────────────────────────────────────

fn default_usage_status() -> String {
    "success".to_owned()
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TurnUsage {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub reasoning_tokens: u64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UsageEntry {
    pub time: u64,
    pub workspace_id: u32,
    pub session_id: u32,
    pub model: String,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub reasoning_tokens: u64,
    pub duration_ms: u64,
    #[serde(default = "default_usage_status")]
    pub status: String,
}

impl Default for UsageEntry {
    fn default() -> Self {
        Self {
            time: 0,
            workspace_id: 1,
            session_id: 1,
            model: String::new(),
            prompt_tokens: 0,
            completion_tokens: 0,
            total_tokens: 0,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
            reasoning_tokens: 0,
            duration_ms: 0,
            status: default_usage_status(),
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UsageStore {
    pub entries: Vec<UsageEntry>,
}

#[derive(Serialize)]
pub struct UsageSummary {
    pub last_turn_tokens: u64,
    pub session_tokens: u64,
    pub workspace_tokens: u64,
    pub total_tokens: u64,
    pub estimated_cost_usd: Option<f64>,
    pub model_totals: Vec<Value>,
}

#[derive(Serialize)]
pub struct DailyTrendPoint {
    pub day: String,
    pub total_tokens: u64,
    pub by_model: BTreeMap<String, u64>,
}

#[derive(Serialize)]
pub struct ModelBreakdownRow {
    pub model: String,
    pub requests: u64,
    pub success_count: u64,
    pub failed_count: u64,
    pub canceled_count: u64,
    pub uncached_input_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub output_tokens: u64,
    pub reasoning_tokens: u64,
    pub total_tokens: u64,
    pub avg_latency_secs: f64,
    pub tps: f64,
    pub estimated_cost_usd: f64,
    pub price: Option<crate::pricing::ModelPrice>,
}

#[derive(Serialize)]
pub struct UsageAnalytics {
    pub stored_records: usize,
    pub filtered_records: usize,
    pub available_models: Vec<String>,
    pub total_requests: u64,
    pub success_count: u64,
    pub failed_count: u64,
    pub canceled_count: u64,
    pub success_rate: f64,
    pub tps: f64,
    pub rpm: f64,
    pub avg_latency_secs: f64,
    pub total_tokens: u64,
    pub total_input_tokens: u64,
    pub uncached_input_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub output_tokens: u64,
    pub reasoning_tokens: u64,
    pub cache_hit_rate: f64,
    pub estimated_cost_usd: f64,
    pub priced_requests: u64,
    pub unpriced_requests: u64,
    pub catalog_source: String,
    pub catalog_count: usize,
    pub catalog_updated_at: u64,
    pub trend_models: Vec<String>,
    pub trend_days: Vec<DailyTrendPoint>,
    pub models: Vec<ModelBreakdownRow>,
}

fn format_local_mm_dd(unix_secs: u64) -> (u64, String) {
    // Shift by +7h for Vietnam local day boundary
    let local_secs = unix_secs.saturating_add(7 * 3600);
    let days = (local_secs / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (local_secs / 86_400, format!("{m}/{d:02}"))
}

impl UsageStore {
    pub fn load(root: &Path) -> Self {
        read_json(&root.join("usage.json"))
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    pub fn clear(&mut self, root: &Path) -> Outcome<usize> {
        let count = self.entries.len();
        self.entries.clear();
        write_json(&root.join("usage.json"), self)?;
        Ok(count)
    }

    pub fn record(
        &mut self,
        root: &Path,
        workspace_id: u32,
        session_id: u32,
        model: &str,
        usage: &TurnUsage,
    ) {
        self.record_outcome(root, workspace_id, session_id, model, usage, 0, "success");
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_outcome(
        &mut self,
        root: &Path,
        workspace_id: u32,
        session_id: u32,
        model: &str,
        usage: &TurnUsage,
        duration_ms: u64,
        status: &str,
    ) {
        let norm_status = match status {
            "failed" | "canceled" => status,
            _ => "success",
        };
        if norm_status == "success"
            && usage.total_tokens == 0
            && usage.prompt_tokens == 0
            && usage.completion_tokens == 0
        {
            return;
        }
        let total = if usage.total_tokens > 0 {
            usage.total_tokens
        } else {
            usage.prompt_tokens + usage.completion_tokens + usage.cache_write_tokens
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.entries.push(UsageEntry {
            time: now,
            workspace_id,
            session_id,
            model: model.to_owned(),
            prompt_tokens: usage.prompt_tokens,
            completion_tokens: usage.completion_tokens,
            total_tokens: total,
            cache_read_tokens: usage.cache_read_tokens,
            cache_write_tokens: usage.cache_write_tokens,
            reasoning_tokens: usage.reasoning_tokens,
            duration_ms,
            status: norm_status.to_owned(),
        });
        if self.entries.len() > 10_000 {
            let drop_count = self.entries.len() - 10_000;
            self.entries.drain(..drop_count);
        }
        let _ = write_json(&root.join("usage.json"), self);
    }

    pub fn summary(
        &self,
        workspace_id: u32,
        session_id: u32,
        pricing: &crate::pricing::PricingStore,
        input_price_per_m: f64,
        output_price_per_m: f64,
    ) -> UsageSummary {
        let last_turn_tokens = self
            .entries
            .iter()
            .rev()
            .find(|e| e.workspace_id == workspace_id && e.session_id == session_id)
            .map(|e| e.total_tokens)
            .unwrap_or(0);
        let session_tokens = self
            .entries
            .iter()
            .filter(|e| e.workspace_id == workspace_id && e.session_id == session_id)
            .map(|e| e.total_tokens)
            .sum();
        let workspace_tokens = self
            .entries
            .iter()
            .filter(|e| e.workspace_id == workspace_id)
            .map(|e| e.total_tokens)
            .sum();
        let total_tokens = self.entries.iter().map(|e| e.total_tokens).sum();

        let mut total_cost = 0.0f64;
        let mut any_priced = false;
        let mut by_model = std::collections::BTreeMap::<String, u64>::new();
        for e in &self.entries {
            *by_model.entry(e.model.clone()).or_default() += e.total_tokens;
            if let Some(price) = pricing.resolve_price(&e.model, input_price_per_m, output_price_per_m)
            {
                any_priced = true;
                total_cost += crate::pricing::compute_entry_cost(
                    &price,
                    e.prompt_tokens,
                    e.completion_tokens,
                    e.cache_read_tokens,
                    e.cache_write_tokens,
                );
            }
        }
        let estimated_cost_usd = any_priced.then_some(total_cost);
        let model_totals = by_model
            .into_iter()
            .map(|(m, tokens)| json!({"model": m, "tokens": tokens}))
            .collect();

        UsageSummary {
            last_turn_tokens,
            session_tokens,
            workspace_tokens,
            total_tokens,
            estimated_cost_usd,
            model_totals,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn analytics(
        &self,
        pricing: &crate::pricing::PricingStore,
        time_range: &str,
        model_filter: Option<&str>,
        workspace_filter: Option<u32>,
        status_filter: Option<&str>,
        fallback_in: f64,
        fallback_out: f64,
    ) -> UsageAnalytics {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let min_time = match time_range {
            "today" => {
                let (today_idx, _) = format_local_mm_dd(now);
                today_idx.saturating_mul(86_400).saturating_sub(7 * 3600)
            }
            "7d" => now.saturating_sub(7 * 86_400),
            "30d" => now.saturating_sub(30 * 86_400),
            _ => 0,
        };
        let model_q = model_filter.map(str::trim).filter(|s| !s.is_empty());
        let status_q = status_filter.map(str::trim).filter(|s| !s.is_empty());

        let mut available_set = std::collections::BTreeSet::<String>::new();
        for e in &self.entries {
            if !e.model.trim().is_empty() {
                available_set.insert(e.model.clone());
            }
        }

        let mut filtered: Vec<&UsageEntry> = Vec::new();
        for e in &self.entries {
            if e.time < min_time {
                continue;
            }
            if let Some(mq) = model_q {
                if !e.model.eq_ignore_ascii_case(mq) {
                    continue;
                }
            }
            if let Some(ws) = workspace_filter {
                if e.workspace_id != ws {
                    continue;
                }
            }
            if let Some(sq) = status_q {
                if !e.status.eq_ignore_ascii_case(sq) {
                    continue;
                }
            }
            filtered.push(e);
        }

        let mut success_count = 0u64;
        let mut failed_count = 0u64;
        let mut canceled_count = 0u64;
        let mut total_tokens = 0u64;
        let mut uncached_input_tokens = 0u64;
        let mut cache_read_tokens = 0u64;
        let mut cache_write_tokens = 0u64;
        let mut output_tokens = 0u64;
        let mut reasoning_tokens = 0u64;
        let mut total_duration_ms = 0u64;
        let mut timed_requests = 0u64;
        let mut estimated_cost_usd = 0.0f64;
        let mut priced_requests = 0u64;
        let mut unpriced_requests = 0u64;
        let mut min_ts = u64::MAX;
        let mut max_ts = 0u64;

        struct ModelAcc {
            requests: u64,
            success_count: u64,
            failed_count: u64,
            canceled_count: u64,
            uncached_input_tokens: u64,
            cache_read_tokens: u64,
            cache_write_tokens: u64,
            output_tokens: u64,
            reasoning_tokens: u64,
            total_tokens: u64,
            duration_ms: u64,
            timed_requests: u64,
            cost_usd: f64,
            price: Option<crate::pricing::ModelPrice>,
        }
        let mut model_map = BTreeMap::<String, ModelAcc>::new();
        let mut day_map = BTreeMap::<u64, (String, BTreeMap<String, u64>, u64)>::new();

        for e in &filtered {
            min_ts = min_ts.min(e.time);
            max_ts = max_ts.max(e.time);
            match e.status.as_str() {
                "failed" => failed_count += 1,
                "canceled" => canceled_count += 1,
                _ => success_count += 1,
            }
            let uncached = if e.cache_read_tokens > e.prompt_tokens {
                e.prompt_tokens
            } else {
                e.prompt_tokens - e.cache_read_tokens
            };
            let row_total = if e.total_tokens > 0 {
                e.total_tokens
            } else {
                uncached + e.cache_read_tokens + e.cache_write_tokens + e.completion_tokens
            };
            total_tokens += row_total;
            uncached_input_tokens += uncached;
            cache_read_tokens += e.cache_read_tokens;
            cache_write_tokens += e.cache_write_tokens;
            output_tokens += e.completion_tokens;
            reasoning_tokens += e.reasoning_tokens;
            if e.duration_ms > 0 {
                total_duration_ms += e.duration_ms;
                timed_requests += 1;
            }

            let price = pricing.resolve_price(&e.model, fallback_in, fallback_out);
            let entry_cost = match &price {
                Some(p) => {
                    priced_requests += 1;
                    crate::pricing::compute_entry_cost(
                        p,
                        e.prompt_tokens,
                        e.completion_tokens,
                        e.cache_read_tokens,
                        e.cache_write_tokens,
                    )
                }
                None => {
                    unpriced_requests += 1;
                    0.0
                }
            };
            estimated_cost_usd += entry_cost;

            let mkey = if e.model.trim().is_empty() {
                "(chưa rõ)".to_owned()
            } else {
                e.model.clone()
            };
            let acc = model_map.entry(mkey.clone()).or_insert_with(|| ModelAcc {
                requests: 0,
                success_count: 0,
                failed_count: 0,
                canceled_count: 0,
                uncached_input_tokens: 0,
                cache_read_tokens: 0,
                cache_write_tokens: 0,
                output_tokens: 0,
                reasoning_tokens: 0,
                total_tokens: 0,
                duration_ms: 0,
                timed_requests: 0,
                cost_usd: 0.0,
                price: price.clone(),
            });
            acc.requests += 1;
            match e.status.as_str() {
                "failed" => acc.failed_count += 1,
                "canceled" => acc.canceled_count += 1,
                _ => acc.success_count += 1,
            }
            acc.uncached_input_tokens += uncached;
            acc.cache_read_tokens += e.cache_read_tokens;
            acc.cache_write_tokens += e.cache_write_tokens;
            acc.output_tokens += e.completion_tokens;
            acc.reasoning_tokens += e.reasoning_tokens;
            acc.total_tokens += row_total;
            if e.duration_ms > 0 {
                acc.duration_ms += e.duration_ms;
                acc.timed_requests += 1;
            }
            acc.cost_usd += entry_cost;

            let (day_idx, day_label) = format_local_mm_dd(e.time);
            let d_entry = day_map
                .entry(day_idx)
                .or_insert_with(|| (day_label, BTreeMap::new(), 0));
            *d_entry.1.entry(mkey).or_default() += row_total;
            d_entry.2 += row_total;
        }

        let total_requests = filtered.len() as u64;
        let success_rate = if total_requests > 0 {
            (success_count as f64 / total_requests as f64) * 100.0
        } else {
            0.0
        };
        let total_input_tokens = uncached_input_tokens + cache_read_tokens + cache_write_tokens;
        let cache_hit_rate = if total_input_tokens > 0 {
            (cache_read_tokens as f64 / total_input_tokens as f64) * 100.0
        } else {
            0.0
        };
        let avg_latency_secs = if timed_requests > 0 {
            (total_duration_ms as f64 / timed_requests as f64) / 1000.0
        } else {
            0.0
        };
        let tps = if total_duration_ms > 0 && output_tokens > 0 {
            output_tokens as f64 / (total_duration_ms as f64 / 1000.0)
        } else {
            0.0
        };
        let rpm = if total_requests > 1 && max_ts > min_ts {
            let span_mins = ((max_ts - min_ts) as f64 / 60.0).max(1.0);
            total_requests as f64 / span_mins
        } else if total_requests > 0 {
            total_requests as f64
        } else {
            0.0
        };

        let mut models: Vec<ModelBreakdownRow> = model_map
            .into_iter()
            .map(|(model, a)| ModelBreakdownRow {
                model,
                requests: a.requests,
                success_count: a.success_count,
                failed_count: a.failed_count,
                canceled_count: a.canceled_count,
                uncached_input_tokens: a.uncached_input_tokens,
                cache_read_tokens: a.cache_read_tokens,
                cache_write_tokens: a.cache_write_tokens,
                output_tokens: a.output_tokens,
                reasoning_tokens: a.reasoning_tokens,
                total_tokens: a.total_tokens,
                avg_latency_secs: if a.timed_requests > 0 {
                    (a.duration_ms as f64 / a.timed_requests as f64) / 1000.0
                } else {
                    0.0
                },
                tps: if a.duration_ms > 0 && a.output_tokens > 0 {
                    a.output_tokens as f64 / (a.duration_ms as f64 / 1000.0)
                } else {
                    0.0
                },
                estimated_cost_usd: a.cost_usd,
                price: a.price,
            })
            .collect();
        models.sort_by(|a, b| b.total_tokens.cmp(&a.total_tokens).then(b.requests.cmp(&a.requests)));

        let mut trend_models: Vec<String> = models.iter().take(6).map(|m| m.model.clone()).collect();
        let has_other = models.len() > 6;
        if has_other {
            trend_models.push("Other".into());
        }
        let top_set: std::collections::BTreeSet<&str> =
            models.iter().take(6).map(|m| m.model.as_str()).collect();

        let all_days: Vec<(u64, (String, BTreeMap<String, u64>, u64))> = day_map.into_iter().collect();
        let start_idx = all_days.len().saturating_sub(30);
        let trend_days = all_days[start_idx..]
            .iter()
            .map(|(_, (day, raw_map, day_total))| {
                let mut by_model = BTreeMap::new();
                for (m, &toks) in raw_map {
                    let bucket = if top_set.contains(m.as_str()) {
                        m.clone()
                    } else {
                        "Other".to_owned()
                    };
                    *by_model.entry(bucket).or_default() += toks;
                }
                DailyTrendPoint {
                    day: day.clone(),
                    total_tokens: *day_total,
                    by_model,
                }
            })
            .collect();

        UsageAnalytics {
            stored_records: self.entries.len(),
            filtered_records: filtered.len(),
            available_models: available_set.into_iter().collect(),
            total_requests,
            success_count,
            failed_count,
            canceled_count,
            success_rate,
            tps,
            rpm,
            avg_latency_secs,
            total_tokens,
            total_input_tokens,
            uncached_input_tokens,
            cache_read_tokens,
            cache_write_tokens,
            output_tokens,
            reasoning_tokens,
            cache_hit_rate,
            estimated_cost_usd,
            priced_requests,
            unpriced_requests,
            catalog_source: pricing.catalog_source.clone(),
            catalog_count: pricing.catalog.len(),
            catalog_updated_at: pricing.updated_at,
            trend_models,
            trend_days,
            models,
        }
    }
}

// ── Personal Memory Store & Time Context (Mốc 6+) ───────────────────────────

pub fn local_time_context() -> String {
    let st = unsafe { GetLocalTime() };
    let weekday = match st.wDayOfWeek {
        0 => "Chủ Nhật",
        1 => "Thứ Hai",
        2 => "Thứ Ba",
        3 => "Thứ Tư",
        4 => "Thứ Năm",
        5 => "Thứ Sáu",
        _ => "Thứ Bảy",
    };
    let period = match st.wHour {
        5..=10 => "Buổi sáng",
        11..=13 => "Buổi trưa",
        14..=17 => "Buổi chiều",
        18..=21 => "Buổi tối",
        _ => "Đêm khuya",
    };
    format!(
        "{weekday}, {:02}/{:02}/{:04} · {:02}:{:02} ({period})",
        st.wDay, st.wMonth, st.wYear, st.wHour, st.wMinute
    )
}

fn default_memory_category() -> String {
    "preference".into()
}

pub fn normalize_category(raw: &str) -> &'static str {
    match raw.trim().to_lowercase().as_str() {
        "profile" | "ho_so" | "personal" => "profile",
        "work" | "cong_viec" | "project" => "work",
        "habit" | "thoi_quen" | "routine" => "habit",
        "context" | "ngu_canh" | "recent" => "context",
        _ => "preference",
    }
}

pub fn category_label(cat: &str) -> &'static str {
    match cat {
        "profile" => "Hồ sơ",
        "work" => "Công việc",
        "habit" => "Thói quen",
        "context" => "Ngữ cảnh",
        _ => "Sở thích",
    }
}

fn normalize_fact_key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

#[derive(Clone, Serialize, Deserialize)]
pub struct MemoryItem {
    pub id: u32,
    pub fact: String,
    #[serde(default = "default_memory_category")]
    pub category: String,
    #[serde(default)]
    pub auto_learned: bool,
    pub workspace_id: Option<u32>,
    pub created_at: u64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MemoryStore {
    pub next_id: u32,
    pub items: Vec<MemoryItem>,
}

impl MemoryStore {
    pub fn load(root: &Path) -> Self {
        let mut store: Self = read_json(&root.join("memory.json"))
            .ok()
            .flatten()
            .unwrap_or_default();
        if store.next_id == 0 {
            store.next_id = store.items.iter().map(|i| i.id).max().unwrap_or(0) + 1;
        }
        store
    }

    pub fn add(&mut self, root: &Path, fact: &str, workspace_id: Option<u32>) -> Outcome<MemoryItem> {
        self.upsert(root, fact, "preference", workspace_id, false, None)
    }

    pub fn upsert(
        &mut self,
        root: &Path,
        fact: &str,
        category: &str,
        workspace_id: Option<u32>,
        auto_learned: bool,
        replace_id: Option<u32>,
    ) -> Outcome<MemoryItem> {
        let trimmed = fact.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 600 {
            return Err("Nội dung ghi nhớ cần từ 1 đến 600 ký tự.".into());
        }
        let cat = normalize_category(category).to_owned();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        if let Some(rid) = replace_id {
            if let Some(existing) = self.items.iter_mut().find(|i| i.id == rid) {
                existing.fact = trimmed.to_owned();
                existing.category = cat;
                existing.auto_learned = auto_learned;
                existing.created_at = now;
                let updated = existing.clone();
                write_json(&root.join("memory.json"), self)?;
                return Ok(updated);
            }
        }

        let norm_new = normalize_fact_key(trimmed);
        if let Some(existing) = self.items.iter().find(|i| {
            (i.workspace_id == workspace_id || i.workspace_id.is_none())
                && normalize_fact_key(&i.fact) == norm_new
        }) {
            return Ok(existing.clone());
        }

        if self.items.len() >= 200 {
            if let Some(pos) = self
                .items
                .iter()
                .position(|i| i.auto_learned && i.category == "context")
                .or_else(|| self.items.iter().position(|i| i.auto_learned))
            {
                self.items.remove(pos);
            } else {
                return Err("Bộ nhớ cá nhân đã đạt giới hạn 200 mục.".into());
            }
        }

        let id = self.next_id.max(1);
        self.next_id = id + 1;
        let item = MemoryItem {
            id,
            fact: trimmed.to_owned(),
            category: cat,
            auto_learned,
            workspace_id,
            created_at: now,
        };
        self.items.push(item.clone());
        write_json(&root.join("memory.json"), self)?;
        Ok(item)
    }

    pub fn remove(&mut self, root: &Path, id: u32) -> Outcome<bool> {
        let before = self.items.len();
        self.items.retain(|item| item.id != id);
        let removed = self.items.len() != before;
        if removed {
            write_json(&root.join("memory.json"), self)?;
        }
        Ok(removed)
    }

    pub fn clear(&mut self, root: &Path) -> Outcome<usize> {
        let count = self.items.len();
        self.items.clear();
        write_json(&root.join("memory.json"), self)?;
        Ok(count)
    }

    pub fn prompt_section(&self, workspace_id: u32) -> String {
        let relevant: Vec<&MemoryItem> = self
            .items
            .iter()
            .filter(|i| i.workspace_id.is_none() || i.workspace_id == Some(workspace_id))
            .collect();
        if relevant.is_empty() {
            return String::new();
        }
        let mut out = String::from(
            "\n\nBộ nhớ cá nhân & sự thấu hiểu về người dùng (tích lũy qua quá trình sử dụng):\n",
        );
        for item in relevant {
            out.push_str(&format!(
                "- [#{} · {}] {}\n",
                item.id,
                category_label(&item.category),
                item.fact
            ));
        }
        out.push_str("Hãy vận dụng sự hiểu biết này thật tinh tế, tự nhiên như người đồng hành hiểu ý lâu năm (gợi ý đúng gu, nhớ bối cảnh công việc/thói quen của họ), tuyệt đối không lặp lại máy móc kiểu \"Theo bộ nhớ của tôi...\".");
        out
    }
}

pub fn should_inspect_for_memory(user_text: &str) -> bool {
    let trimmed = user_text.trim();
    let word_count = trimmed.split_whitespace().count();
    if word_count < 4 || trimmed.chars().count() > 2_500 {
        return false;
    }
    if word_count >= 12 {
        return true;
    }
    let lower = trimmed.to_lowercase();
    const CUES: &[&str] = &[
        "tôi ", "mình ", "anh ", "em ", "tớ ", "thích", "ghét", "thường", "hay ", "đang làm",
        "dự án", "công việc", "tên là", "gọi tôi", "chơi game", "nghe nhạc", "thức khuya",
        "buổi sáng", "buổi tối", "mệt", "áp lực", "muốn", "cần ", "gu của", "thói quen",
        "i am", "i'm", "my ", "i like", "i prefer", "i usually", "working on", "call me",
    ];
    CUES.iter().any(|cue| lower.contains(cue))
}

pub fn parse_extracted_memories(raw: &str) -> Vec<(String, String, Option<u32>)> {
    let trimmed = raw.trim();
    let json_slice = trimmed
        .find('{')
        .and_then(|start| trimmed.rfind('}').map(|end| &trimmed[start..=end]))
        .or_else(|| {
            trimmed
                .find('[')
                .and_then(|start| trimmed.rfind(']').map(|end| &trimmed[start..=end]))
        })
        .unwrap_or(trimmed);
    let Ok(parsed) = serde_json::from_str::<Value>(json_slice) else {
        return Vec::new();
    };
    let arr = parsed["items"]
        .as_array()
        .or_else(|| parsed["facts"].as_array())
        .or_else(|| parsed.as_array());
    let Some(items) = arr else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in items.iter().take(3) {
        let Some(fact) = entry["fact"]
            .as_str()
            .map(str::trim)
            .filter(|s| s.chars().count() >= 6 && s.chars().count() <= 400)
        else {
            continue;
        };
        let cat = normalize_category(entry["category"].as_str().unwrap_or("preference")).to_owned();
        let replace_id = entry["replace_id"].as_u64().map(|v| v as u32);
        out.push((fact.to_owned(), cat, replace_id));
    }
    out
}

// ── Quick Notes / Todo per Workspace (Mốc 6) ─────────────────────────────────

#[derive(Clone, Serialize, Deserialize)]
pub struct NoteEntry {
    pub id: u32,
    pub text: String,
    pub done: bool,
    pub created_at: u64,
}

pub fn notes_path(root: &Path, workspace_id: u32) -> PathBuf {
    let folder = if workspace_id == 1 {
        "default".into()
    } else {
        workspace_id.to_string()
    };
    root.join("workspaces").join(folder).join("notes.json")
}

pub fn manage_notes(
    root: &Path,
    workspace_id: u32,
    action: &str,
    text: Option<&str>,
    id: Option<u32>,
) -> Outcome<Value> {
    let path = notes_path(root, workspace_id);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut notes: Vec<NoteEntry> = read_json(&path)?.unwrap_or_default();
    match action {
        "list" => Ok(json!({"notes": notes})),
        "add" => {
            let content = text.unwrap_or("").trim();
            if content.is_empty() || content.chars().count() > 1_000 {
                return Err("Nội dung ghi chú cần từ 1 đến 1.000 ký tự.".into());
            }
            let next_id = notes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
            let entry = NoteEntry {
                id: next_id,
                text: content.to_owned(),
                done: false,
                created_at: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            };
            notes.push(entry.clone());
            write_json(&path, &notes)?;
            Ok(json!({"added": entry, "total": notes.len()}))
        }
        "complete" => {
            let target = id.ok_or("Cần mã số ghi chú cần đánh dấu hoàn thành.")?;
            let item = notes
                .iter_mut()
                .find(|n| n.id == target)
                .ok_or("Không tìm thấy ghi chú với mã này.")?;
            item.done = true;
            let updated = item.clone();
            write_json(&path, &notes)?;
            Ok(json!({"completed": updated}))
        }
        "delete" => {
            let target = id.ok_or("Cần mã số ghi chú cần xóa.")?;
            let before = notes.len();
            notes.retain(|n| n.id != target);
            write_json(&path, &notes)?;
            Ok(json!({"deleted": before != notes.len(), "remaining": notes.len()}))
        }
        "clear_done" => {
            let before = notes.len();
            notes.retain(|n| !n.done);
            write_json(&path, &notes)?;
            Ok(json!({"removed": before - notes.len(), "remaining": notes.len()}))
        }
        _ => Err("Hành động ghi chú không hợp lệ.".into()),
    }
}

// ── Background Voice Timers / Pomodoro (Mốc 6) ───────────────────────────────

struct ActiveTimer {
    id: u32,
    label: String,
    ends_at: Instant,
    cancelled: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct TimerManager {
    next_id: AtomicU32,
    timers: Mutex<Vec<ActiveTimer>>,
}

impl TimerManager {
    pub fn start(
        self: &Arc<Self>,
        seconds: u64,
        label: String,
        on_fire: impl FnOnce(String) + Send + 'static,
    ) -> Outcome<Value> {
        if !(3..=86_400).contains(&seconds) {
            return Err("Thời gian hẹn cần từ 3 giây đến 24 giờ.".into());
        }
        let mut guard = self.timers.lock().unwrap();
        guard.retain(|t| !t.cancelled.load(Ordering::SeqCst) && t.ends_at > Instant::now());
        if guard.len() >= 12 {
            return Err("Đang có tối đa 12 bộ hẹn giờ chạy cùng lúc.".into());
        }
        let id = self.next_id.fetch_add(1, Ordering::SeqCst) + 1;
        let clean_label = if label.trim().is_empty() {
            format!("Hẹn giờ #{id}")
        } else {
            label.trim().chars().take(120).collect()
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        guard.push(ActiveTimer {
            id,
            label: clean_label.clone(),
            ends_at: Instant::now() + Duration::from_secs(seconds),
            cancelled: cancelled.clone(),
        });
        drop(guard);

        let mgr = self.clone();
        let fire_label = clean_label.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_secs(seconds)).await;
            if cancelled.load(Ordering::SeqCst) {
                return;
            }
            mgr.timers.lock().unwrap().retain(|t| t.id != id);
            on_fire(fire_label);
        });

        Ok(json!({"id": id, "label": clean_label, "seconds": seconds, "status": "started"}))
    }

    pub fn list(&self) -> Value {
        let now = Instant::now();
        let mut guard = self.timers.lock().unwrap();
        guard.retain(|t| !t.cancelled.load(Ordering::SeqCst) && t.ends_at > now);
        let items: Vec<Value> = guard
            .iter()
            .map(|t| {
                json!({
                    "id": t.id,
                    "label": t.label,
                    "remaining_seconds": t.ends_at.saturating_duration_since(now).as_secs()
                })
            })
            .collect();
        json!({"timers": items})
    }

    pub fn cancel(&self, id: Option<u32>) -> Value {
        let mut guard = self.timers.lock().unwrap();
        let mut count = 0usize;
        for t in guard.iter() {
            if id.is_none() || id == Some(t.id) {
                t.cancelled.store(true, Ordering::SeqCst);
                count += 1;
            }
        }
        guard.retain(|t| !t.cancelled.load(Ordering::SeqCst));
        json!({"cancelled_count": count})
    }
}

// ── Clipboard Reader (Mốc 6) ─────────────────────────────────────────────────

pub fn read_clipboard_text() -> Outcome<Value> {
    unsafe {
        OpenClipboard(None).map_err(|_| "Không mở được Clipboard của Windows.")?;
        struct ClipGuard;
        impl Drop for ClipGuard {
            fn drop(&mut self) {
                unsafe {
                    let _ = CloseClipboard();
                }
            }
        }
        let _guard = ClipGuard;
        let Ok(handle) = GetClipboardData(CF_UNICODETEXT) else {
            return Ok(json!({"empty": true, "text": ""}));
        };
        if handle.is_invalid() {
            return Ok(json!({"empty": true, "text": ""}));
        }
        let hglobal = HGLOBAL(handle.0);
        let ptr = GlobalLock(hglobal) as *const u16;
        if ptr.is_null() {
            return Ok(json!({"empty": true, "text": ""}));
        }
        let mut len = 0usize;
        while len < 24_000 && *ptr.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(ptr, len);
        let text = String::from_utf16_lossy(slice);
        let _ = GlobalUnlock(hglobal);
        Ok(json!({
            "empty": text.trim().is_empty(),
            "truncated": len == 24_000,
            "text": text
        }))
    }
}

// ── Active Window Vision Capture -> Base64 PNG (Mốc 6) ───────────────────────

pub(crate) fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub fn capture_active_window_data_url() -> Outcome<(String, String)> {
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

    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return Err("Không xác định được cửa sổ đang mở.".into());
        }
        let mut title_buf = [0u16; 256];
        let title_len = GetWindowTextW(fg, &mut title_buf) as usize;
        let window_title = if title_len > 0 {
            String::from_utf16_lossy(&title_buf[..title_len])
        } else {
            "Cửa sổ hiện tại".into()
        };

        let mut rect = RECT::default();
        GetWindowRect(fg, &mut rect).map_err(|_| "Không đọc được kích thước cửa sổ đang mở.")?;
        let w = (rect.right - rect.left).clamp(64, 3840);
        let h = (rect.bottom - rect.top).clamp(64, 2160);

        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return Err("Không đọc được khung hình màn hình.".into());
        }
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        let hbmp: HBITMAP = CreateCompatibleBitmap(screen_dc, w, h);
        let old = SelectObject(mem_dc, hbmp.into());
        let ok = BitBlt(mem_dc, 0, 0, w, h, Some(screen_dc), rect.left, rect.top, SRCCOPY).is_ok();
        let _ = SelectObject(mem_dc, old);
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);
        if !ok || hbmp.is_invalid() {
            if !hbmp.is_invalid() {
                let _ = DeleteObject(hbmp.into());
            }
            return Err("Chụp cửa sổ đang mở thất bại.".into());
        }

        let tmp_dir = tempfile::Builder::new()
            .prefix("jarvis-vision-")
            .tempdir()
            .map_err(|e| e.to_string())?;
        let tmp_path = tmp_dir.path().join("capture.png");

        let mut token = 0usize;
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: 0,
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        let mut saved = false;
        if GdiplusStartup(&mut token, &input, std::ptr::null_mut()) == 0 {
            let mut gp_bmp = 0isize;
            if GdipCreateBitmapFromHBITMAP(hbmp.0 as isize, 0, &mut gp_bmp) == 0 && gp_bmp != 0 {
                let png_clsid = GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
                let mut wide: Vec<u16> = tmp_path.to_string_lossy().encode_utf16().collect();
                wide.push(0);
                saved = GdipSaveImageToFile(gp_bmp, wide.as_ptr(), &png_clsid, 0) == 0;
                let _ = GdipDisposeImage(gp_bmp);
            }
            GdiplusShutdown(token);
        }
        let _ = DeleteObject(hbmp.into());
        if !saved {
            return Err("Không mã hóa được ảnh cửa sổ.".into());
        }
        let png_bytes = fs::read(&tmp_path).map_err(|e| e.to_string())?;
        let data_url = format!("data:image/png;base64,{}", encode_base64(&png_bytes));
        Ok((window_title, data_url))
    }
}

// ── GPU / VRAM via DXGI + Windows Read-Only Diagnostics (Mốc 5 & Mốc 6) ──────

pub fn query_gpus() -> Vec<Value> {
    use windows::core::Interface;
    let mut gpus = Vec::new();
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
            return gpus;
        };
        let mut idx = 0u32;
        while let Ok(adapter) = factory.EnumAdapters1(idx) {
            idx += 1;
            let Ok(desc) = adapter.GetDesc1() else {
                continue;
            };
            let end = desc
                .Description
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(desc.Description.len());
            let name = String::from_utf16_lossy(&desc.Description[..end])
                .trim()
                .to_owned();
            if name.is_empty() || name.contains("Microsoft Basic Render Driver") {
                continue;
            }
            let vram_total_mb = (desc.DedicatedVideoMemory as u64) / (1024 * 1024);
            let vram_used_mb = adapter
                .cast::<IDXGIAdapter3>()
                .ok()
                .and_then(|a3| {
                    let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
                    a3.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info)
                        .ok()
                        .map(|_| info.CurrentUsage / (1024 * 1024))
                });
            gpus.push(json!({
                "name": name,
                "vram_total_mb": vram_total_mb,
                "vram_used_mb": vram_used_mb,
            }));
        }
    }
    gpus
}

pub fn diagnose_windows(minutes: u32) -> Outcome<Value> {
    let lookback_ms = u64::from(minutes.clamp(5, 1440)) * 60_000;
    let now_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let mut sys = System::new();
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_exe(UpdateKind::OnlyIfNotSet),
    );
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    sys.refresh_cpu_usage();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cpu().with_memory(),
    );

    let cpu_cores = sys.cpus().len().max(1) as f32;
    let mut procs: Vec<(String, u32, f32, u64)> = sys
        .processes()
        .iter()
        .map(|(pid, p)| {
            (
                p.name().to_string_lossy().into_owned(),
                pid.as_u32(),
                p.cpu_usage() / cpu_cores,
                p.memory() / (1024 * 1024),
            )
        })
        .collect();

    procs.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    let top_cpu: Vec<Value> = procs
        .iter()
        .take(6)
        .map(|(n, pid, cpu, mem)| json!({"name": n, "pid": pid, "cpu_percent": (cpu * 10.0).round() / 10.0, "memory_mb": mem}))
        .collect();

    procs.sort_by(|a, b| b.3.cmp(&a.3));
    let top_mem: Vec<Value> = procs
        .iter()
        .take(6)
        .map(|(n, pid, cpu, mem)| json!({"name": n, "pid": pid, "memory_mb": mem, "cpu_percent": (cpu * 10.0).round() / 10.0}))
        .collect();

    let disks = Disks::new_with_refreshed_list();
    let disk_report: Vec<Value> = disks
        .list()
        .iter()
        .filter(|d| d.total_space() > 0)
        .map(|d| {
            json!({
                "mount": d.mount_point().to_string_lossy(),
                "free_gb": (d.available_space() as f64 / 1_073_741_824.0 * 10.0).round() / 10.0,
                "total_gb": (d.total_space() as f64 / 1_073_741_824.0 * 10.0).round() / 10.0,
                "used_percent": ((d.total_space() - d.available_space()) as f64 / d.total_space() as f64 * 1000.0).round() / 10.0,
            })
        })
        .collect();

    let query = format!(
        "*[System[(Level=1 or Level=2 or Level=3) and TimeCreated[timediff(@SystemTime) <= {lookback_ms}]]]"
    );
    let mut events = Vec::new();
    for log_name in ["Application", "System"] {
        if let Ok(out) = Command::new("wevtutil.exe")
            .args([
                "qe",
                log_name,
                &format!("/q:{query}"),
                "/c:5",
                "/rd:true",
                "/f:text",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
                if !text.is_empty() {
                    let truncated: String = text.chars().take(1_800).collect();
                    events.push(json!({"log": log_name, "recent_entries": truncated}));
                }
            }
        }
    }

    Ok(json!({
        "collected_at_epoch": now_epoch,
        "lookback_minutes": minutes,
        "source": "sysinfo + DXGI + Windows Event Log (wevtutil)",
        "global_cpu_percent": sys.global_cpu_usage(),
        "memory_used_mb": sys.used_memory() / (1024 * 1024),
        "memory_total_mb": sys.total_memory() / (1024 * 1024),
        "gpus": query_gpus(),
        "disks": disk_report,
        "top_cpu_processes": top_cpu,
        "top_memory_processes": top_mem,
        "windows_events": events,
    }))
}

#[allow(dead_code)]
fn _unused_handle(h: HANDLE) -> HANDLE {
    h
}

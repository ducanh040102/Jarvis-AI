use crate::{chat::Outcome, read_json, write_json};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, path::Path, time::Duration};

const MODELS_DEV_URL: &str = "https://models.dev/api.json";
const LITELLM_URL: &str =
    "https://raw.githubusercontent.com/BerriAI/litellm/main/model_prices_and_context_window.json";

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ModelPrice {
    pub input_per_m: f64,
    pub output_per_m: f64,
    pub cache_read_per_m: f64,
    pub cache_write_per_m: f64,
    pub source: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PricingStore {
    pub updated_at: u64,
    pub catalog_source: String,
    pub catalog: BTreeMap<String, ModelPrice>,
    pub overrides: BTreeMap<String, ModelPrice>,
}

impl PricingStore {
    pub fn load(root: &Path) -> Self {
        read_json(&root.join("pricing.json"))
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    pub fn save(&self, root: &Path) -> Outcome<()> {
        write_json(&root.join("pricing.json"), self)
    }

    pub fn set_override(&mut self, root: &Path, model: &str, mut price: ModelPrice) -> Outcome<()> {
        let key = model.trim().to_ascii_lowercase();
        if key.is_empty() {
            return Err("Tên model không được để trống.".into());
        }
        if !price.input_per_m.is_finite()
            || !price.output_per_m.is_finite()
            || !price.cache_read_per_m.is_finite()
            || !price.cache_write_per_m.is_finite()
            || price.input_per_m < 0.0
            || price.output_per_m < 0.0
            || price.cache_read_per_m < 0.0
            || price.cache_write_per_m < 0.0
        {
            return Err("Đơn giá phải là số không âm.".into());
        }
        price.source = "override".into();
        self.overrides.insert(key, price);
        self.save(root)
    }

    pub fn clear_override(&mut self, root: &Path, model: &str) -> Outcome<bool> {
        let key = model.trim().to_ascii_lowercase();
        let removed = self.overrides.remove(&key).is_some();
        if removed {
            self.save(root)?;
        }
        Ok(removed)
    }

    pub fn resolve_price(
        &self,
        model: &str,
        fallback_in: f64,
        fallback_out: f64,
    ) -> Option<ModelPrice> {
        let lower = model.trim().to_ascii_lowercase();
        if lower.is_empty() {
            return None;
        }
        if is_local_model(&lower) {
            return Some(ModelPrice {
                input_per_m: 0.0,
                output_per_m: 0.0,
                cache_read_per_m: 0.0,
                cache_write_per_m: 0.0,
                source: "local".into(),
            });
        }

        if let Some(p) = lookup_override(&self.overrides, &lower) {
            return Some(p);
        }
        if let Some(p) = lookup_fuzzy(&self.catalog, &lower) {
            return Some(p);
        }
        let builtins = builtin_prices();
        if let Some(p) = lookup_fuzzy(&builtins, &lower) {
            return Some(p);
        }
        if fallback_in > 0.0 || fallback_out > 0.0 {
            return Some(ModelPrice {
                input_per_m: fallback_in,
                output_per_m: fallback_out,
                cache_read_per_m: fallback_in,
                cache_write_per_m: fallback_in,
                source: "default".into(),
            });
        }
        None
    }
}

fn is_local_model(lower: &str) -> bool {
    lower.contains("dự phòng")
        || lower.contains(".gguf")
        || (lower.starts_with("qwen") && !lower.contains('/'))
}

fn strip_provider_prefix(key: &str) -> &str {
    key.rsplit('/').next().unwrap_or(key)
}

fn strip_variant_suffixes(raw: &str) -> String {
    let mut s = raw.trim().to_ascii_lowercase();
    for suffix in ["-high", "-medium", "-low", "-minimal", "-thinking", ":free"] {
        if let Some(stripped) = s.strip_suffix(suffix) {
            s = stripped.to_owned();
        }
    }
    // Strip trailing -YYYYMMDD or -YYYY-MM-DD date tag
    if s.len() > 9 {
        let tail = &s[s.len() - 9..];
        if tail.starts_with("-20") && tail[1..].bytes().all(|b| b.is_ascii_digit()) {
            s.truncate(s.len() - 9);
        }
    }
    if s.len() > 11 {
        let tail = &s[s.len() - 11..];
        if tail.starts_with("-20")
            && tail.as_bytes()[5] == b'-'
            && tail.as_bytes()[8] == b'-'
        {
            s.truncate(s.len() - 11);
        }
    }
    s
}

fn lookup_override(map: &BTreeMap<String, ModelPrice>, lower: &str) -> Option<ModelPrice> {
    if let Some(p) = map.get(lower) {
        return Some(p.clone());
    }
    let bare = strip_provider_prefix(lower);
    if bare != lower {
        if let Some(p) = map.get(bare) {
            return Some(p.clone());
        }
    }
    None
}

fn lookup_fuzzy(map: &BTreeMap<String, ModelPrice>, lower: &str) -> Option<ModelPrice> {
    if map.is_empty() {
        return None;
    }
    let bare = strip_provider_prefix(lower);
    let stripped_full = strip_variant_suffixes(lower);
    let stripped_bare = strip_variant_suffixes(bare);

    for cand in [lower, bare, stripped_full.as_str(), stripped_bare.as_str()] {
        if let Some(p) = map.get(cand) {
            return Some(p.clone());
        }
    }

    // Longest prefix match (key >= 5 chars) against bare/stripped name
    let mut best: Option<(&str, &ModelPrice)> = None;
    for (k, v) in map {
        let k_bare = strip_provider_prefix(k);
        if k_bare.len() < 5 {
            continue;
        }
        let matches = stripped_bare == k_bare
            || stripped_bare.starts_with(&format!("{k_bare}-"))
            || stripped_bare.starts_with(&format!("{k_bare}."))
            || k_bare.starts_with(&format!("{stripped_bare}-"));
        if matches && best.is_none_or(|(bk, _)| k_bare.len() > bk.len()) {
            best = Some((k_bare, v));
        }
    }
    best.map(|(_, v)| v.clone())
}

pub fn compute_entry_cost(
    price: &ModelPrice,
    prompt_tokens: u64,
    completion_tokens: u64,
    cache_read: u64,
    cache_write: u64,
) -> f64 {
    let uncached_input = if cache_read > prompt_tokens {
        prompt_tokens
    } else {
        prompt_tokens - cache_read
    };
    (uncached_input as f64 / 1_000_000.0) * price.input_per_m
        + (cache_read as f64 / 1_000_000.0) * price.cache_read_per_m
        + (cache_write as f64 / 1_000_000.0) * price.cache_write_per_m
        + (completion_tokens as f64 / 1_000_000.0) * price.output_per_m
}

pub fn builtin_prices() -> BTreeMap<String, ModelPrice> {
    let entries: &[(&str, f64, f64, f64, f64)] = &[
        // OpenAI
        ("gpt-4o", 2.50, 10.00, 1.25, 2.50),
        ("gpt-4o-mini", 0.15, 0.60, 0.075, 0.15),
        ("gpt-4.1", 2.00, 8.00, 0.50, 2.00),
        ("gpt-4.1-mini", 0.40, 1.60, 0.10, 0.40),
        ("gpt-4.1-nano", 0.10, 0.40, 0.025, 0.10),
        ("gpt-5", 1.25, 10.00, 0.125, 1.25),
        ("gpt-5-mini", 0.25, 2.00, 0.025, 0.25),
        ("gpt-5-nano", 0.05, 0.40, 0.005, 0.05),
        ("gpt-6-astra", 2.50, 10.00, 0.25, 2.50),
        ("gpt-6-luna", 0.40, 1.60, 0.04, 0.40),
        ("o1", 15.00, 60.00, 7.50, 15.00),
        ("o3", 2.00, 8.00, 0.50, 2.00),
        ("o3-mini", 1.10, 4.40, 0.55, 1.10),
        ("o4-mini", 1.10, 4.40, 0.275, 1.10),
        // Anthropic
        ("claude-3-5-sonnet", 3.00, 15.00, 0.30, 3.75),
        ("claude-3-5-haiku", 0.80, 4.00, 0.08, 1.00),
        ("claude-3-7-sonnet", 3.00, 15.00, 0.30, 3.75),
        ("claude-sonnet-4", 3.00, 15.00, 0.30, 3.75),
        ("claude-opus-4", 15.00, 75.00, 1.50, 18.75),
        ("claude-haiku-4-5", 1.00, 5.00, 0.10, 1.25),
        ("claude-sonnet-4-5", 3.00, 15.00, 0.30, 3.75),
        ("claude-opus-4-5", 5.00, 25.00, 0.50, 6.25),
        ("claude-haiku-5", 1.00, 5.00, 0.10, 1.25),
        ("claude-haiku-5-5", 1.00, 5.00, 0.10, 1.25),
        ("claude-sonnet-5", 3.00, 15.00, 0.30, 3.75),
        ("claude-sonnet-5-5", 3.00, 15.00, 0.30, 3.75),
        ("claude-opus-5", 15.00, 75.00, 1.50, 18.75),
        ("claude-opus-5-5", 15.00, 75.00, 1.50, 18.75),
        // Google
        ("gemini-2.0-flash", 0.10, 0.40, 0.025, 0.10),
        ("gemini-2.5-flash", 0.30, 2.50, 0.075, 0.30),
        ("gemini-2.5-pro", 1.25, 10.00, 0.31, 1.25),
        ("gemini-3-flash", 0.50, 3.00, 0.05, 0.50),
        ("gemini-3.8-flash", 0.50, 3.00, 0.05, 0.50),
        ("gemini-3-pro", 2.00, 12.00, 0.20, 2.00),
        // DeepSeek
        ("deepseek-chat", 0.27, 1.10, 0.07, 0.27),
        ("deepseek-reasoner", 0.55, 2.19, 0.14, 0.55),
    ];

    entries
        .iter()
        .map(|&(name, input, output, cache_read, cache_write)| {
            (
                name.to_owned(),
                ModelPrice {
                    input_per_m: input,
                    output_per_m: output,
                    cache_read_per_m: cache_read,
                    cache_write_per_m: cache_write,
                    source: "builtin".into(),
                },
            )
        })
        .collect()
}

pub fn parse_models_dev(raw: &str) -> Outcome<BTreeMap<String, ModelPrice>> {
    let root: Value =
        serde_json::from_str(raw).map_err(|_| "Dữ liệu models.dev không phải JSON hợp lệ.")?;
    let providers = root
        .as_object()
        .ok_or("Cấu trúc models.dev không đúng định dạng.")?;
    let mut out = BTreeMap::new();

    for (provider_id, provider_val) in providers {
        let Some(models) = provider_val.get("models").and_then(Value::as_object) else {
            continue;
        };
        for (model_id, model_val) in models {
            let Some(cost) = model_val.get("cost").and_then(Value::as_object) else {
                continue;
            };
            let input = cost
                .get("input")
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite() && *v >= 0.0);
            let output = cost
                .get("output")
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite() && *v >= 0.0);
            let (Some(in_rate), Some(out_rate)) = (input, output) else {
                continue;
            };
            let cache_read = cost
                .get("cache_read")
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(0.0);
            let cache_write = cost
                .get("cache_write")
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(in_rate);

            let price = ModelPrice {
                input_per_m: in_rate,
                output_per_m: out_rate,
                cache_read_per_m: cache_read,
                cache_write_per_m: cache_write,
                source: "models.dev".into(),
            };
            let m_lower = model_id.trim().to_ascii_lowercase();
            let p_lower = provider_id.trim().to_ascii_lowercase();
            if !m_lower.is_empty() {
                out.entry(m_lower.clone()).or_insert_with(|| price.clone());
                if !p_lower.is_empty() {
                    out.insert(format!("{p_lower}/{m_lower}"), price);
                }
            }
        }
    }

    if out.is_empty() {
        return Err("Không trích xuất được đơn giá nào từ models.dev.".into());
    }
    Ok(out)
}

pub fn parse_litellm(raw: &str) -> Outcome<BTreeMap<String, ModelPrice>> {
    let root: Value =
        serde_json::from_str(raw).map_err(|_| "Dữ liệu LiteLLM không phải JSON hợp lệ.")?;
    let entries = root
        .as_object()
        .ok_or("Cấu trúc LiteLLM không đúng định dạng.")?;
    let mut out = BTreeMap::new();

    for (raw_key, val) in entries {
        if raw_key == "sample_spec" {
            continue;
        }
        let Some(obj) = val.as_object() else {
            continue;
        };
        let input_tok = obj
            .get("input_cost_per_token")
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite() && *v >= 0.0);
        let output_tok = obj
            .get("output_cost_per_token")
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite() && *v >= 0.0);
        let (Some(in_tok), Some(out_tok)) = (input_tok, output_tok) else {
            continue;
        };
        let in_m = in_tok * 1_000_000.0;
        let out_m = out_tok * 1_000_000.0;
        let cache_read_m = obj
            .get("cache_read_input_token_cost")
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| v * 1_000_000.0)
            .unwrap_or(0.0);
        let cache_write_m = obj
            .get("cache_creation_input_token_cost")
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| v * 1_000_000.0)
            .unwrap_or(in_m);

        let key = raw_key.trim().to_ascii_lowercase();
        if !key.is_empty() {
            out.insert(
                key,
                ModelPrice {
                    input_per_m: in_m,
                    output_per_m: out_m,
                    cache_read_per_m: cache_read_m,
                    cache_write_per_m: cache_write_m,
                    source: "litellm".into(),
                },
            );
        }
    }

    if out.is_empty() {
        return Err("Không trích xuất được đơn giá nào từ LiteLLM.".into());
    }
    Ok(out)
}

async fn fetch_text(client: &reqwest::Client, url: &str) -> Outcome<String> {
    let resp = client
        .get(url)
        .timeout(Duration::from_secs(25))
        .send()
        .await
        .map_err(|e| format!("Không kết nối được tới {url}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Máy chủ {url} trả HTTP {}.", resp.status().as_u16()));
    }
    resp.text()
        .await
        .map_err(|e| format!("Lỗi đọc dữ liệu từ {url}: {e}"))
}

pub async fn fetch_catalog(
    client: &reqwest::Client,
    source: &str,
) -> Outcome<(String, BTreeMap<String, ModelPrice>)> {
    match source.trim().to_ascii_lowercase().as_str() {
        "litellm" => {
            let raw = fetch_text(client, LITELLM_URL).await?;
            Ok(("litellm".into(), parse_litellm(&raw)?))
        }
        "models.dev" => {
            let raw = fetch_text(client, MODELS_DEV_URL).await?;
            Ok(("models.dev".into(), parse_models_dev(&raw)?))
        }
        _ => match fetch_text(client, MODELS_DEV_URL).await {
            Ok(raw) => match parse_models_dev(&raw) {
                Ok(map) => Ok(("models.dev".into(), map)),
                Err(_) => {
                    let raw2 = fetch_text(client, LITELLM_URL).await?;
                    Ok(("litellm".into(), parse_litellm(&raw2)?))
                }
            },
            Err(err1) => {
                let raw2 = fetch_text(client, LITELLM_URL)
                    .await
                    .map_err(|err2| format!("{err1} | Fallback LiteLLM: {err2}"))?;
                Ok(("litellm".into(), parse_litellm(&raw2)?))
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_models_dev_and_litellm_and_resolves_fuzzy_models() {
        let mdev = r#"{
            "anthropic": {
                "models": {
                    "claude-sonnet-4-5": {
                        "cost": { "input": 3.0, "output": 15.0, "cache_read": 0.3, "cache_write": 3.75 }
                    }
                }
            }
        }"#;
        let parsed_mdev = parse_models_dev(mdev).unwrap();
        assert_eq!(parsed_mdev["claude-sonnet-4-5"].input_per_m, 3.0);
        assert_eq!(parsed_mdev["anthropic/claude-sonnet-4-5"].cache_read_per_m, 0.3);

        let litellm = r#"{
            "sample_spec": {},
            "gpt-4.1": {
                "input_cost_per_token": 0.000002,
                "output_cost_per_token": 0.000008,
                "cache_read_input_token_cost": 0.0000005
            }
        }"#;
        let parsed_l = parse_litellm(litellm).unwrap();
        assert!((parsed_l["gpt-4.1"].input_per_m - 2.0).abs() < 1e-9);
        assert!((parsed_l["gpt-4.1"].output_per_m - 8.0).abs() < 1e-9);
        assert!((parsed_l["gpt-4.1"].cache_read_per_m - 0.5).abs() < 1e-9);

        let mut store = PricingStore {
            catalog: parsed_mdev,
            ..Default::default()
        };
        let p_haiku = store.resolve_price("cc/claude-haiku-5-5", 0.0, 0.0).unwrap();
        assert_eq!(p_haiku.input_per_m, 1.0);
        assert_eq!(p_haiku.output_per_m, 5.0);

        let p_sonnet = store
            .resolve_price("cc/claude-sonnet-4-5-20250929", 0.0, 0.0)
            .unwrap();
        assert_eq!(p_sonnet.source, "models.dev");
        assert_eq!(p_sonnet.cache_read_per_m, 0.3);

        let p_local = store
            .resolve_price("Qwen3.5-4B-Q4_K_M · dự phòng", 2.0, 8.0)
            .unwrap();
        assert_eq!(p_local.source, "local");
        assert_eq!(p_local.input_per_m, 0.0);

        // Cache-aware cost: 1M prompt with 800K cache_read -> 200K uncached * $3 + 800K * $0.3 + 100K cache_write * $3.75 + 100K output * $15
        let cost = compute_entry_cost(&p_sonnet, 1_000_000, 100_000, 800_000, 100_000);
        let expected = 0.2 * 3.0 + 0.8 * 0.3 + 0.1 * 3.75 + 0.1 * 15.0;
        assert!((cost - expected).abs() < 1e-9);

        let tmp = tempfile::tempdir().unwrap();
        store
            .set_override(
                tmp.path(),
                "cc/claude-haiku-5-5",
                ModelPrice {
                    input_per_m: 1.5,
                    output_per_m: 6.0,
                    cache_read_per_m: 0.15,
                    cache_write_per_m: 1.8,
                    source: String::new(),
                },
            )
            .unwrap();
        let overridden = PricingStore::load(tmp.path())
            .resolve_price("cc/claude-haiku-5-5", 0.0, 0.0)
            .unwrap();
        assert_eq!(overridden.source, "override");
        assert_eq!(overridden.input_per_m, 1.5);
    }
}

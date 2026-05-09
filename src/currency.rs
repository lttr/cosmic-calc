// SPDX-License-Identifier: MPL-2.0

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const API_BASE: &str = "https://api.frankfurter.dev/v1/latest";
const TTL_SECS: u64 = 60 * 60;
const DEFAULT_TARGET: &str = "CZK";
const CZK_FALLBACK_TARGET: &str = "EUR";

#[derive(Clone, Debug)]
pub struct Conversion {
    pub amount: f64,
    pub from: String,
    pub to: String,
    pub raw: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CachedBase {
    pub fetched_unix: u64,
    pub rates: HashMap<String, f64>,
}

pub type Cache = HashMap<String, CachedBase>;

#[derive(Deserialize)]
struct FrankfurterResponse {
    rates: HashMap<String, f64>,
}

pub fn parse(input: &str) -> Option<Conversion> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }

    let bytes = s.as_bytes();
    let mut end = 0;
    let mut saw_digit = false;
    for (i, &b) in bytes.iter().enumerate() {
        let is_sign = (b == b'+' || b == b'-') && i == 0;
        let is_num = b.is_ascii_digit() || b == b'.' || b == b',';
        if is_sign || is_num {
            if b.is_ascii_digit() {
                saw_digit = true;
            }
            end = i + 1;
        } else {
            break;
        }
    }
    if !saw_digit {
        return None;
    }
    let num_str = s[..end].replace(',', ".");
    let amount: f64 = num_str.parse().ok()?;

    let rest = s[end..].trim();
    let mut parts = rest.split_whitespace();
    let from = parts.next()?;
    if !is_code(from) {
        return None;
    }
    let from = from.to_ascii_uppercase();

    let to = match parts.next() {
        None => default_target(&from),
        Some(kw) if kw.eq_ignore_ascii_case("in") || kw.eq_ignore_ascii_case("to") => {
            let t = parts.next()?;
            if !is_code(t) {
                return None;
            }
            if parts.next().is_some() {
                return None;
            }
            t.to_ascii_uppercase()
        }
        _ => return None,
    };

    Some(Conversion {
        amount,
        from,
        to,
        raw: s.to_string(),
    })
}

fn is_code(s: &str) -> bool {
    s.len() == 3 && s.chars().all(|c| c.is_ascii_alphabetic())
}

fn default_target(from: &str) -> String {
    if from == "CZK" {
        CZK_FALLBACK_TARGET.to_string()
    } else {
        DEFAULT_TARGET.to_string()
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn lookup<'a>(cache: &'a Cache, base: &str) -> Option<&'a HashMap<String, f64>> {
    let entry = cache.get(base)?;
    let age = now_unix().saturating_sub(entry.fetched_unix);
    if age <= TTL_SECS {
        Some(&entry.rates)
    } else {
        None
    }
}

pub fn insert(cache: &mut Cache, base: String, rates: HashMap<String, f64>) {
    cache.insert(
        base,
        CachedBase {
            fetched_unix: now_unix(),
            rates,
        },
    );
}

pub fn cache_path() -> Option<PathBuf> {
    let mut p = dirs::cache_dir()?;
    p.push("cosmic-calc");
    p.push("rates.json");
    Some(p)
}

pub fn load_cache() -> Cache {
    let Some(path) = cache_path() else {
        return Cache::new();
    };
    let Ok(bytes) = std::fs::read(&path) else {
        return Cache::new();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

pub fn save_cache(cache: &Cache) {
    let Some(path) = cache_path() else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let Ok(bytes) = serde_json::to_vec_pretty(cache) else {
        return;
    };
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, &bytes).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

pub async fn fetch_base(base: String) -> Result<HashMap<String, f64>, String> {
    let url = format!("{API_BASE}?base={base}");
    let resp = reqwest::get(&url).await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let body: FrankfurterResponse = resp.json().await.map_err(|e| e.to_string())?;
    let mut rates = body.rates;
    rates.insert(base, 1.0);
    Ok(rates)
}

pub fn format_num_only(v: f64) -> String {
    if v.is_finite() && v.fract() == 0.0 && v.abs() < 1e16 {
        format!("{}", v as i64)
    } else {
        format!("{:.2}", v)
    }
}

pub fn format_amount(v: f64, code: &str) -> String {
    format!("{} {}", format_num_only(v), code)
}

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelQuotaInfo {
    pub category: String,
    pub limit_type: String,
    pub percentage_remaining: Option<u8>,
    pub is_exhausted: bool,
    pub reset_time: Option<String>,
}

/// Parses the tab-separated output returned by `agy --print "/usage"`.
#[must_use]
pub fn parse_usage_output(output: &str) -> Vec<ModelQuotaInfo> {
    let mut results = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = trimmed.split('\t').collect();
        if parts.len() >= 3 {
            let category = parts[0].trim().to_string();
            let limit_type = parts[1].trim().to_string();
            let val_str = parts[2].trim();
            let reset_time = parts
                .get(3)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

            let (percentage_remaining, is_exhausted) = if val_str == "0%" {
                (Some(0), true)
            } else if val_str.ends_with('%') {
                if let Ok(pct) = val_str.trim_end_matches('%').parse::<u8>() {
                    (Some(pct), pct == 0)
                } else {
                    (None, false)
                }
            } else if val_str.to_lowercase() == "disabled" || val_str.to_lowercase() == "exhausted"
            {
                (Some(0), true)
            } else {
                (None, false)
            };

            results.push(ModelQuotaInfo {
                category,
                limit_type,
                percentage_remaining,
                is_exhausted,
                reset_time,
            });
        }
    }
    results
}

fn days_from_civil(mut y: i64, m: u32, d: u32) -> i64 {
    y -= if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u32;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe as i64 - 719468
}

fn parse_tz_offset(s: &str) -> Option<i64> {
    if let Some((h, m)) = s.split_once(':') {
        let hours: i64 = h.parse().ok()?;
        let mins: i64 = m.parse().ok()?;
        Some(hours * 3600 + mins * 60)
    } else if s.len() == 4 {
        let hours: i64 = s[..2].parse().ok()?;
        let mins: i64 = s[2..].parse().ok()?;
        Some(hours * 3600 + mins * 60)
    } else if let Ok(hours) = s.parse::<i64>() {
        Some(hours * 3600)
    } else {
        None
    }
}

/// Parses an RFC 3339 / ISO 8601 or integer string into Unix epoch seconds.
#[must_use]
pub fn parse_reset_time_epoch(reset_time_str: &str) -> Option<u64> {
    let s = reset_time_str.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(epoch) = s.parse::<u64>() {
        return Some(epoch);
    }

    let (date_part, time_and_tz) = if let Some(idx) = s.find('T').or_else(|| s.find(' ')) {
        (&s[..idx], &s[idx + 1..])
    } else {
        return None;
    };

    let date_parts: Vec<&str> = date_part.split('-').collect();
    if date_parts.len() != 3 {
        return None;
    }
    let year: i64 = date_parts[0].parse().ok()?;
    let month: u32 = date_parts[1].parse().ok()?;
    let day: u32 = date_parts[2].parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    let (time_part, offset_secs) = if let Some(rest) = time_and_tz
        .strip_suffix('Z')
        .or_else(|| time_and_tz.strip_suffix('z'))
    {
        (rest, 0i64)
    } else if let Some(idx) = time_and_tz.rfind('+') {
        let (t, off) = time_and_tz.split_at(idx);
        let off_secs = parse_tz_offset(&off[1..])?;
        (t, -off_secs)
    } else if let Some(idx) = time_and_tz.rfind('-') {
        let (t, off) = time_and_tz.split_at(idx);
        let off_secs = parse_tz_offset(&off[1..])?;
        (t, off_secs)
    } else {
        (time_and_tz, 0i64)
    };

    let time_clean = if let Some(dot_idx) = time_part.find('.') {
        &time_part[..dot_idx]
    } else {
        time_part
    };

    let time_parts: Vec<&str> = time_clean.split(':').collect();
    if time_parts.len() != 3 {
        return None;
    }
    let hour: u32 = time_parts[0].parse().ok()?;
    let minute: u32 = time_parts[1].parse().ok()?;
    let second: u32 = time_parts[2].parse().ok()?;
    if hour > 23 || minute > 59 || second > 60 {
        return None;
    }

    let days = days_from_civil(year, month, day);
    let seconds_in_day = hour as i64 * 3600 + minute as i64 * 60 + second as i64;
    let total_secs = days * 86400 + seconds_in_day + offset_secs;
    if total_secs >= 0 {
        Some(total_secs as u64)
    } else {
        None
    }
}

/// Computes the earliest reset epoch timestamp across all quota items.
#[must_use]
pub fn compute_next_earliest_reset(quotas: &[ModelQuotaInfo]) -> Option<u64> {
    quotas
        .iter()
        .filter_map(|q| q.reset_time.as_deref().and_then(parse_reset_time_epoch))
        .min()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct QuotaCache {
    pub last_fetched_epoch: u64,
    pub next_earliest_reset: Option<u64>,
    pub quotas: Vec<ModelQuotaInfo>,
}

impl QuotaCache {
    #[must_use]
    pub fn new(last_fetched_epoch: u64, quotas: Vec<ModelQuotaInfo>) -> Self {
        let next_earliest_reset = compute_next_earliest_reset(&quotas);
        Self {
            last_fetched_epoch,
            next_earliest_reset,
            quotas,
        }
    }

    #[must_use]
    pub fn read_from_file(runtime_dir: &std::path::Path) -> Option<Self> {
        let path = runtime_dir.join("quota_cache.json");
        if !path.exists() {
            return None;
        }
        let content = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&content).ok()
    }

    pub fn write_to_file(&self, runtime_dir: &std::path::Path) -> std::io::Result<()> {
        if !runtime_dir.exists() {
            std::fs::create_dir_all(runtime_dir)?;
        }
        let path = runtime_dir.join("quota_cache.json");
        let content = serde_json::to_string_pretty(self)?;
        std::fs::write(path, content)
    }
}

/// Evaluates whether all discovered model quota categories are exhausted.
#[must_use]
pub fn are_all_quotas_exhausted(quotas: &[ModelQuotaInfo]) -> bool {
    !quotas.is_empty() && quotas.iter().all(|q| q.is_exhausted)
}

/// Evaluates whether the cached quota information is stale based on TTL and reset timestamps.
#[must_use]
pub fn is_quota_cache_stale(cache: &QuotaCache, now_epoch: u64, ttl_secs: u64) -> bool {
    if cache.quotas.is_empty() {
        return true;
    }
    if now_epoch >= cache.last_fetched_epoch.saturating_add(ttl_secs) {
        return true;
    }
    if let Some(reset_epoch) = cache.next_earliest_reset {
        if now_epoch >= reset_epoch {
            return true;
        }
    }
    false
}

/// Determines if a model identifier matches a quota category in a version-safe manner.
#[must_use]
pub fn model_matches_category(model_id: &str, category: &str) -> bool {
    let mid = model_id.to_lowercase().replace('_', "-");
    let cat = category.to_lowercase().replace('_', "-");

    if mid == cat {
        return true;
    }

    // Argon / Preview isolation
    let cat_is_argon = cat.contains("argon");
    let mid_is_argon = mid.contains("argon");
    if cat_is_argon || mid_is_argon {
        return cat_is_argon && mid_is_argon;
    }

    // Gemini tier
    if mid.contains("gemini") {
        if !cat.contains("gemini") {
            return false;
        }
        return matches_version_tokens(&cat, &mid);
    }

    // Claude tier
    if mid.contains("claude") {
        if cat.contains("claude and gpt") || cat == "claude models" {
            return true;
        }
        if !cat.contains("claude") {
            return false;
        }
        // Sub-family isolation (opus, sonnet, haiku)
        let families = ["opus", "sonnet", "haiku"];
        for fam in families {
            let cat_has = cat.contains(fam);
            let mid_has = mid.contains(fam);
            if cat_has != mid_has && (cat_has || mid_has) {
                if cat_has && !mid_has {
                    return false;
                }
                if mid_has && families.iter().any(|&f| f != fam && cat.contains(f)) {
                    return false;
                }
            }
        }
        return matches_version_tokens(&cat, &mid);
    }

    // GPT tier
    if mid.contains("gpt") {
        let cat_is_oss = cat.contains("oss") || cat.contains("120b");
        let mid_is_oss = mid.contains("oss") || mid.contains("120b");
        if cat_is_oss || mid_is_oss {
            return cat_is_oss && mid_is_oss;
        }
        if cat.contains("claude and gpt") || cat == "gpt models" || cat.contains("gpt") {
            return true;
        }
        return false;
    }

    cat.contains(&mid) || mid.contains(&cat)
}

fn matches_version_tokens(cat: &str, mid: &str) -> bool {
    let cat_norm = cat.replace('.', "-");
    let mid_norm = mid.replace('.', "-");
    let known_versions = ["5-5", "4-6", "3-8", "3-7", "3-5"];
    for v in known_versions {
        if cat_norm.contains(v) && !mid_norm.contains(v) {
            return false;
        }
        if mid_norm.contains(v) {
            for other_v in known_versions {
                if v != other_v && cat_norm.contains(other_v) {
                    return false;
                }
            }
        }
    }
    true
}

/// Determines if a specific model ID falls into a quota-exhausted category based on parse_usage_output.
#[must_use]
pub fn is_model_exhausted(model_id: &str, usage_list: &[ModelQuotaInfo]) -> bool {
    for quota in usage_list {
        if !quota.is_exhausted {
            continue;
        }
        if model_matches_category(model_id, &quota.category) {
            return true;
        }
    }
    false
}

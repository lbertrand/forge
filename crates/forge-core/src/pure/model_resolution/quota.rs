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

#[must_use]
pub fn parse_tz_offset(offset_str: &str) -> Option<i64> {
    if let Some((hours_str, minutes_str)) = offset_str.split_once(':') {
        let hours: i64 = hours_str.parse().ok()?;
        let minutes: i64 = minutes_str.parse().ok()?;
        Some(hours * 3600 + minutes * 60)
    } else if offset_str.len() == 4 {
        let hours: i64 = offset_str[..2].parse().ok()?;
        let minutes: i64 = offset_str[2..].parse().ok()?;
        Some(hours * 3600 + minutes * 60)
    } else if let Ok(hours) = offset_str.parse::<i64>() {
        Some(hours * 3600)
    } else {
        None
    }
}

/// Parses an RFC 3339 / ISO 8601 or integer string into Unix epoch seconds.
#[must_use]
pub fn parse_reset_time_epoch(reset_time_str: &str) -> Option<u64> {
    let trimmed_reset_time = reset_time_str.trim();
    if trimmed_reset_time.is_empty() {
        return None;
    }
    if let Ok(epoch) = trimmed_reset_time.parse::<u64>() {
        return Some(epoch);
    }

    let delimiter_idx = trimmed_reset_time
        .find('T')
        .or_else(|| trimmed_reset_time.find(' '))?;
    let (date_part, time_and_tz) = (
        &trimmed_reset_time[..delimiter_idx],
        &trimmed_reset_time[delimiter_idx + 1..],
    );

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
        let (time_token, offset_token) = time_and_tz.split_at(idx);
        let parsed_offset_secs = parse_tz_offset(&offset_token[1..])?;
        (time_token, -parsed_offset_secs)
    } else if let Some(idx) = time_and_tz.rfind('-') {
        let (time_token, offset_token) = time_and_tz.split_at(idx);
        let parsed_offset_secs = parse_tz_offset(&offset_token[1..])?;
        (time_token, parsed_offset_secs)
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
        crate::fs_utils::read_json_file(&path)
    }

    pub fn write_to_file(&self, runtime_dir: &std::path::Path) -> std::io::Result<()> {
        let path = runtime_dir.join("quota_cache.json");
        crate::fs_utils::write_json_file(&path, self)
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
    if let Some(reset_epoch) = cache.next_earliest_reset
        && now_epoch >= reset_epoch
    {
        return true;
    }
    false
}

fn matches_argon_tier(normalized_model_id: &str, normalized_category: &str) -> Option<bool> {
    let category_is_argon = normalized_category.contains("argon");
    let model_is_argon = normalized_model_id.contains("argon");
    if category_is_argon || model_is_argon {
        Some(category_is_argon && model_is_argon)
    } else {
        None
    }
}

fn matches_gemini_tier(normalized_model_id: &str, normalized_category: &str) -> Option<bool> {
    if !normalized_model_id.contains("gemini") {
        return None;
    }
    if !normalized_category.contains("gemini") {
        return Some(false);
    }
    Some(matches_version_tokens(
        normalized_category,
        normalized_model_id,
    ))
}

fn matches_claude_tier(normalized_model_id: &str, normalized_category: &str) -> Option<bool> {
    if !normalized_model_id.contains("claude") {
        return None;
    }
    if normalized_category.contains("claude and gpt") || normalized_category == "claude models" {
        return Some(true);
    }
    if !normalized_category.contains("claude") {
        return Some(false);
    }
    // Sub-family isolation (opus, sonnet, haiku)
    let candidate_families = ["opus", "sonnet", "haiku"];
    for family_name in candidate_families {
        let category_has_family = normalized_category.contains(family_name);
        let model_has_family = normalized_model_id.contains(family_name);
        if category_has_family != model_has_family && (category_has_family || model_has_family) {
            if category_has_family && !model_has_family {
                return Some(false);
            }
            if model_has_family
                && candidate_families.iter().any(|&other_family| {
                    other_family != family_name && normalized_category.contains(other_family)
                })
            {
                return Some(false);
            }
        }
    }
    Some(matches_version_tokens(
        normalized_category,
        normalized_model_id,
    ))
}

fn matches_gpt_tier(normalized_model_id: &str, normalized_category: &str) -> Option<bool> {
    if !normalized_model_id.contains("gpt") {
        return None;
    }
    if normalized_category.contains("claude and gpt")
        || normalized_category == "gpt models"
        || normalized_category == "gpt"
    {
        return Some(true);
    }
    let category_is_oss =
        normalized_category.contains("oss") || normalized_category.contains("120b");
    let model_is_oss = normalized_model_id.contains("oss") || normalized_model_id.contains("120b");
    if category_is_oss || model_is_oss {
        return Some(category_is_oss && model_is_oss);
    }
    if normalized_category.contains("gpt") {
        return Some(true);
    }
    Some(false)
}

fn matches_version_tokens(normalized_category: &str, normalized_model_id: &str) -> bool {
    let category_normalized = normalized_category.replace('.', "-");
    let model_normalized = normalized_model_id.replace('.', "-");
    let known_versions = ["5-5", "4-6", "3-8", "3-7", "3-5"];
    for version_token in known_versions {
        if category_normalized.contains(version_token) && !model_normalized.contains(version_token)
        {
            return false;
        }
        if model_normalized.contains(version_token) {
            for other_version_token in known_versions {
                if version_token != other_version_token
                    && category_normalized.contains(other_version_token)
                {
                    return false;
                }
            }
        }
    }
    true
}

/// Determines if a model identifier matches a quota category in a version-safe manner.
#[must_use]
pub fn model_matches_category(model_id: &str, category: &str) -> bool {
    let normalized_model_id = model_id.to_lowercase().replace('_', "-");
    let normalized_category = category.to_lowercase().replace('_', "-");

    if normalized_model_id == normalized_category {
        return true;
    }

    if let Some(matched) = matches_argon_tier(&normalized_model_id, &normalized_category) {
        return matched;
    }

    if let Some(matched) = matches_gemini_tier(&normalized_model_id, &normalized_category) {
        return matched;
    }

    if let Some(matched) = matches_claude_tier(&normalized_model_id, &normalized_category) {
        return matched;
    }

    if let Some(matched) = matches_gpt_tier(&normalized_model_id, &normalized_category) {
        return matched;
    }

    normalized_category.contains(&normalized_model_id)
        || normalized_model_id.contains(&normalized_category)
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

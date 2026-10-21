use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonaModelConfig {
    pub model: String,
    /// Reported by `forge status` only. Defaulted because these matrices are
    /// produced by an LLM: without it, one persona missing an effort value throws
    /// away an otherwise usable matrix.
    #[serde(default)]
    pub effort: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PersonaMatrix {
    /// Persona name -> model. Deliberately *not* defaulted: a matrix with no
    /// assignments is useless, and callers already discard empty ones.
    pub assignments: HashMap<String, PersonaModelConfig>,
    /// Reported by `forge status` only. Defaulted for the same reason as
    /// `PersonaModelConfig::effort`; absent metadata reads as "not active".
    #[serde(default)]
    pub adversarial_pairing_active: bool,
    /// Hash of the available model catalog when this matrix was resolved.
    /// Defaulted for backwards compatibility with existing cached matrices.
    #[serde(default)]
    pub catalog_hash: Option<String>,
}

pub const MANDATORY_PERSONAS: &[&str] = &[
    "smith",
    "inspector",
    "auditor",
    "analyst",
    "planner",
    "foreman",
    "chief",
    "integrator",
];

/// Checks whether a matrix contains entries for all mandatory Forge personas.
#[must_use]
pub fn has_all_mandatory_personas(matrix: &PersonaMatrix) -> bool {
    MANDATORY_PERSONAS
        .iter()
        .all(|p| matrix.assignments.contains_key(*p))
}

/// Parses available model identifiers from `agy models` output.
#[must_use]
pub fn parse_available_model_ids(models_output: &str) -> Vec<String> {
    models_output
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty()
                || trimmed.starts_with("Fetching")
                || trimmed.starts_with("Available")
                || trimmed.starts_with('#')
            {
                None
            } else {
                trimmed
                    .split_whitespace()
                    .next()
                    .map(|s| s.trim().to_string())
            }
        })
        .collect()
}

/// Computes a deterministic hash of the available model IDs.
#[must_use]
pub fn compute_catalog_hash(model_ids: &[String]) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let mut sorted = model_ids.to_vec();
    sorted.sort();
    let mut hasher = DefaultHasher::new();
    sorted.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

impl PersonaMatrix {
    #[must_use]
    pub fn get(&self, persona_name: &str) -> Option<&PersonaModelConfig> {
        self.assignments.get(persona_name)
    }

    #[must_use]
    pub fn read_from_file(runtime_dir: &std::path::Path) -> Option<Self> {
        let path = runtime_dir.join("persona_matrix.json");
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
        let path = runtime_dir.join("persona_matrix.json");
        let content = serde_json::to_string_pretty(self)?;
        std::fs::write(path, content)
    }
}

/// Determines if a given CLI model supports the `--effort` flag.
/// Models such as Claude or GPT variants do not accept `--effort` parameters in `agy`.
#[must_use]
pub fn supports_effort(model: Option<&str>) -> bool {
    let Some(m) = model else {
        return true;
    };
    let lower = m.to_lowercase();
    !lower.contains("claude") && !lower.contains("gpt")
}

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

    let (time_part, offset_secs) = if let Some(rest) =
        time_and_tz.strip_suffix('Z').or_else(|| time_and_tz.strip_suffix('z'))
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

/// Checks if a PersonaMatrix contains any model that is currently exhausted based on parse_usage_output.
#[must_use]
pub fn matrix_has_exhausted_models(matrix: &PersonaMatrix, usage_output: &str) -> bool {
    let usage_list = parse_usage_output(usage_output);
    if usage_list.is_empty() {
        return false;
    }
    matrix
        .assignments
        .values()
        .any(|cfg| is_model_exhausted(&cfg.model, &usage_list))
}

/// Determines if a PersonaMatrix is stale based on real-time usage quota output.
/// A matrix is considered stale if:
/// 1. The matrix does not contain all mandatory Forge personas.
/// 2. Any currently assigned model belongs to an exhausted quota category.
/// 3. Adversarial pairing is inactive (`!adversarial_pairing_active`), but multiple distinct
///    vendor/provider categories now have available quota (recovery / upgrade path).
#[must_use]
pub fn is_matrix_stale(matrix: &PersonaMatrix, usage_output: &str) -> bool {
    if !has_all_mandatory_personas(matrix) {
        return true;
    }

    let usage_list = parse_usage_output(usage_output);
    if usage_list.is_empty() {
        return false;
    }

    if matrix
        .assignments
        .values()
        .any(|cfg| is_model_exhausted(&cfg.model, &usage_list))
    {
        return true;
    }

    if !matrix.adversarial_pairing_active {
        let mut category_available: HashMap<&str, bool> = HashMap::new();
        for q in &usage_list {
            let entry = category_available.entry(&q.category).or_insert(true);
            if q.is_exhausted {
                *entry = false;
            }
        }
        let available_categories_count =
            category_available.values().filter(|&&avail| avail).count();
        if available_categories_count >= 2 {
            return true;
        }
    }

    false
}

/// Checks if a PersonaMatrix is stale against the available model catalog.
/// Returns true if:
/// 1. Any assigned model in the matrix is missing from `available_model_ids` (model deprecated/renamed).
/// 2. `matrix.catalog_hash` is recorded and does not match the computed hash of `available_model_ids` (new models added or catalog changed).
#[must_use]
pub fn is_matrix_stale_against_catalog(
    matrix: &PersonaMatrix,
    available_model_ids: &[String],
) -> bool {
    if available_model_ids.is_empty() {
        return false;
    }

    // Check if an assigned model no longer exists
    if matrix.assignments.values().any(|cfg| {
        !available_model_ids
            .iter()
            .any(|id| id.eq_ignore_ascii_case(&cfg.model))
    }) {
        return true;
    }

    // Check if catalog hash changed (if a catalog hash was previously recorded)
    if let Some(ref saved_hash) = matrix.catalog_hash {
        let current_hash = compute_catalog_hash(available_model_ids);
        if saved_hash != &current_hash {
            return true;
        }
    }

    false
}

/// Trait abstraction for retrieving model quota status and running classification prompts.
pub trait ModelQuotaProvider: Send + Sync {
    fn fetch_usage_output(&self, bin_path: &str) -> Option<String>;
    fn fetch_models_output(&self, bin_path: &str) -> Option<String>;
    fn execute_classification_prompt(&self, bin_path: &str, prompt: &str) -> Option<String>;
}

fn run_command_with_timeout(
    mut cmd: std::process::Command,
    timeout: std::time::Duration,
) -> Option<String> {
    use std::io::Read;
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::null());

    let mut child = crate::process_manager::ProcessManager::spawn_in_group(cmd).ok()?;
    let pgid = child.id() as i32;
    let mut stdout = child.stdout.take()?;

    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        let _ = tx.send(buf);
    });

    match rx.recv_timeout(timeout) {
        Ok(buf) => {
            let _ = child.wait();
            String::from_utf8(buf).ok()
        }
        Err(_) => {
            let _ = crate::process_manager::ProcessManager::kill_group(pgid);
            let _ = child.kill();
            let _ = child.wait();
            None
        }
    }
}

/// Production implementation of ModelQuotaProvider that spawns external CLI commands.
#[derive(Debug, Clone, Copy, Default)]
pub struct CLIModelQuotaProvider;

impl ModelQuotaProvider for CLIModelQuotaProvider {
    fn fetch_usage_output(&self, bin_path: &str) -> Option<String> {
        let mut cmd = std::process::Command::new(bin_path);
        cmd.arg("--log-file")
            .arg("/dev/stderr")
            .arg("--dangerously-skip-permissions")
            .arg("--print")
            .arg("/usage");
        run_command_with_timeout(cmd, std::time::Duration::from_secs(15))
    }

    fn fetch_models_output(&self, bin_path: &str) -> Option<String> {
        let mut cmd = std::process::Command::new(bin_path);
        cmd.arg("models");
        run_command_with_timeout(cmd, std::time::Duration::from_secs(15))
    }

    fn execute_classification_prompt(&self, bin_path: &str, prompt: &str) -> Option<String> {
        let mut cmd = std::process::Command::new(bin_path);
        cmd.arg("--log-file")
            .arg("/dev/stderr")
            .arg("--disable-slash-commands")
            .arg("--effort")
            .arg("medium")
            .arg("--print")
            .arg(prompt);
        run_command_with_timeout(cmd, std::time::Duration::from_secs(90))
    }
}

/// Provider that reports no quota information at all, so model resolution falls
/// back to whatever the persona matrix already holds. Used only by tests; no
/// production path constructs it.
#[cfg(any(test, feature = "test-support"))]
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopModelQuotaProvider;

#[cfg(any(test, feature = "test-support"))]
impl ModelQuotaProvider for NoopModelQuotaProvider {
    fn fetch_usage_output(&self, _bin_path: &str) -> Option<String> {
        None
    }
    fn fetch_models_output(&self, _bin_path: &str) -> Option<String> {
        None
    }
    fn execute_classification_prompt(&self, _bin_path: &str, _prompt: &str) -> Option<String> {
        None
    }
}

/// Loads the PersonaMatrix from disk, verifies it against real-time usage quotas,
/// and re-classifies via LLM if any assigned model is exhausted or if no matrix exists.
pub fn resolve_or_reclassify_matrix(
    runtime_dir: &std::path::Path,
    provider_bin: &str,
    quota_provider: &dyn ModelQuotaProvider,
) -> PersonaMatrix {
    let usage_output = quota_provider.fetch_usage_output(provider_bin);
    resolve_or_reclassify_matrix_with_usage(
        runtime_dir,
        provider_bin,
        quota_provider,
        usage_output.as_deref(),
    )
}

/// Variant of `resolve_or_reclassify_matrix` that accepts pre-fetched usage output.
pub fn resolve_or_reclassify_matrix_with_usage(
    runtime_dir: &std::path::Path,
    provider_bin: &str,
    quota_provider: &dyn ModelQuotaProvider,
    usage_output: Option<&str>,
) -> PersonaMatrix {
    let cached_matrix = PersonaMatrix::read_from_file(runtime_dir);

    if let Some(models_output) = quota_provider.fetch_models_output(provider_bin) {
        let available_ids = parse_available_model_ids(&models_output);
        let catalog_hash = compute_catalog_hash(&available_ids);

        // If we had a cached matrix, check if it's still fresh against the catalog and usage
        if let Some(m) = cached_matrix.as_ref() {
            let is_stale = !has_all_mandatory_personas(m)
                || is_matrix_stale_against_catalog(m, &available_ids)
                || usage_output.is_some_and(|usage| is_matrix_stale(m, usage));
            if !is_stale {
                return m.clone();
            }
        }

        let prompt = build_classification_prompt(&models_output, usage_output);
        let response_json = quota_provider.execute_classification_prompt(provider_bin, &prompt);
        let new_matrix = response_json.as_deref().and_then(parse_ai_matrix_json);
        if let Some(mut matrix) = new_matrix.filter(|m| !m.assignments.is_empty()) {
            matrix.catalog_hash = Some(catalog_hash);
            let _ = matrix.write_to_file(runtime_dir);
            return matrix;
        }
    } else if let Some(m) = cached_matrix.as_ref() {
        let is_stale = !has_all_mandatory_personas(m)
            || usage_output.is_some_and(|usage| is_matrix_stale(m, usage));
        if !is_stale {
            return m.clone();
        }
    }

    cached_matrix.unwrap_or_default()
}

/// Builds a pure AI classification prompt asking AGY to map available models to personas based on intent.
/// Zero vendor or model name knowledge is hardcoded in Rust source code.
#[must_use]
pub fn build_classification_prompt(
    available_models_output: &str,
    usage_output: Option<&str>,
) -> String {
    let usage_section = if let Some(usage) = usage_output.filter(|s| !s.trim().is_empty()) {
        let parsed = parse_usage_output(usage);
        let exhausted: Vec<_> = parsed
            .iter()
            .filter(|q| q.is_exhausted)
            .map(|q| format!("- {} ({})", q.category, q.limit_type))
            .collect();

        if !exhausted.is_empty() {
            format!(
                "\n\nReal-time Model Quota Warning:\nThe following provider/model categories are currently EXHAUSTED (0% quota remaining):\n{}\nDO NOT assign models from these exhausted categories.",
                exhausted.join("\n")
            )
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    format!(
        r#"# FORGE PERSONA MODEL RESOLUTION PROTOCOL
CRITICAL: DO NOT CALL ANY TOOLS. DO NOT READ FILES, RUN COMMANDS, OR SEARCH THE WORKSPACE. ALL INFORMATION NEEDED IS CONTAINED IN THIS PROMPT. IMMEDIATELY RETURN ONLY THE JSON OBJECT.

Analyze the list of available CLI models below and assign the most appropriate model and reasoning effort level (low|medium|high) for each Forge persona role based on their operational intent.

Available Models Output:
{}{}

Persona Intents & Operational Requirements:
- smith (Builder): High-volume code generation and TDD refactoring (effort: medium).
- inspector (Behavioral Reviewer): Rigorous verification of behavioral specifications; should use a DIFFERENT provider architecture than smith if multiple vendors are present to guarantee genuine adversarial review (effort: high).
- auditor (Industrial Compliance): Maximum reasoning depth for security, quality gates, and compliance audits (effort: high).
- analyst (Product Vision): Architectural reasoning and product specification decomposition (effort: high).
- planner (Blueprint Contracts): High-precision interface and contract formulation (effort: high).
- foreman (Task Dispatcher): Fast status evaluation and baton passing (effort: medium).
- chief (Final Acceptance): Independent high-reasoning final sign-off (effort: high).
- integrator (Industrial Merge): Clean workspace branch merging, global verification, and archival sweep (effort: medium).

Return ONLY a single valid JSON object in this exact schema with no extra text or markdown formatting:
{{
  "assignments": {{
    "smith": {{ "model": "selected_model_id", "effort": "medium" }},
    "inspector": {{ "model": "selected_model_id", "effort": "high" }},
    "auditor": {{ "model": "selected_model_id", "effort": "high" }},
    "analyst": {{ "model": "selected_model_id", "effort": "high" }},
    "planner": {{ "model": "selected_model_id", "effort": "high" }},
    "foreman": {{ "model": "selected_model_id", "effort": "medium" }},
    "chief": {{ "model": "selected_model_id", "effort": "high" }},
    "integrator": {{ "model": "selected_model_id", "effort": "medium" }}
  }},
  "adversarial_pairing_active": true
}}"#,
        available_models_output.trim(),
        usage_section
    )
}

/// Parses the JSON response returned by the AGY AI classification prompt.
#[must_use]
pub fn parse_ai_matrix_json(json_str: &str) -> Option<PersonaMatrix> {
    let trimmed = json_str.trim();
    if let Ok(matrix) = serde_json::from_str::<PersonaMatrix>(trimmed) {
        return Some(matrix);
    }

    // Try finding code block ```json ... ``` or ``` ... ```
    if let Some(start) = trimmed.find("```json") {
        let content = &trimmed[start + 7..];
        if let Some(end) = content.rfind("```") {
            let candidate = content[..end].trim();
            if let Ok(matrix) = serde_json::from_str::<PersonaMatrix>(candidate) {
                return Some(matrix);
            }
        }
    } else if let Some(start) = trimmed.find("```") {
        let content = &trimmed[start + 3..];
        if let Some(end) = content.rfind("```") {
            let candidate = content[..end].trim();
            if let Ok(matrix) = serde_json::from_str::<PersonaMatrix>(candidate) {
                return Some(matrix);
            }
        }
    }

    // Try extracting between outermost braces
    if let Some((start, end)) = trimmed
        .find('{')
        .zip(trimmed.rfind('}'))
        .filter(|&(start, end)| start < end)
    {
        let candidate = &trimmed[start..=end];
        if let Ok(matrix) = serde_json::from_str::<PersonaMatrix>(candidate) {
            return Some(matrix);
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_build_classification_prompt() {
        let sample_models = "model-a   Model A (Fast)\nmodel-b   Model B (Pro)";
        let prompt = build_classification_prompt(sample_models, None);
        assert!(prompt.contains("FORGE PERSONA MODEL RESOLUTION PROTOCOL"));
        assert!(prompt.contains("model-a   Model A (Fast)"));
    }

    #[test]
    fn should_parse_usage_output() {
        let sample_usage = "Gemini Models\tWeekly Limit Remaining\t51%\t2026-08-18T20:37:06Z\nClaude and GPT models\tWeekly Limit Remaining\t0%\t2026-08-18T22:43:50Z";
        let parsed = parse_usage_output(sample_usage);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].category, "Gemini Models");
        assert_eq!(parsed[0].percentage_remaining, Some(51));
        assert!(!parsed[0].is_exhausted);

        assert_eq!(parsed[1].category, "Claude and GPT models");
        assert_eq!(parsed[1].percentage_remaining, Some(0));
        assert!(parsed[1].is_exhausted);

        let prompt = build_classification_prompt("model-a", Some(sample_usage));
        assert!(prompt.contains("Claude and GPT models"));
        assert!(prompt.contains("EXHAUSTED"));
    }

    #[test]
    fn should_parse_ai_matrix_json() {
        let json_payload = r#"{
  "assignments": {
    "smith": { "model": "model-a", "effort": "medium" },
    "inspector": { "model": "model-b", "effort": "high" }
  },
  "adversarial_pairing_active": true
}"#;
        let matrix = parse_ai_matrix_json(json_payload).expect("Failed to parse JSON");
        assert!(matrix.adversarial_pairing_active);
        assert_eq!(matrix.get("smith").unwrap().model, "model-a");
        assert_eq!(matrix.get("inspector").unwrap().model, "model-b");
    }

    #[test]
    fn should_parse_fenced_markdown_json() {
        let fenced_json = r#"```json
{
  "assignments": {
    "smith": { "model": "model-a", "effort": "low" }
  },
  "adversarial_pairing_active": false
}
```"#;
        let matrix = parse_ai_matrix_json(fenced_json).expect("Failed to parse fenced JSON");
        assert!(!matrix.adversarial_pairing_active);
        assert_eq!(matrix.get("smith").unwrap().model, "model-a");
    }

    #[test]
    fn should_parse_json_with_surrounding_commentary() {
        let response = r#"Here is the requested model resolution matrix:
```json
{
  "assignments": {
    "smith": { "model": "gemini-3.7-flash-medium", "effort": "medium" },
    "inspector": { "model": "claude-sonnet-4-6", "effort": "high" }
  },
  "adversarial_pairing_active": true
}
```
Please let me know if you need changes."#;
        let matrix =
            parse_ai_matrix_json(response).expect("Failed to parse response with commentary");
        assert!(matrix.adversarial_pairing_active);
        assert_eq!(
            matrix.get("smith").unwrap().model,
            "gemini-3.7-flash-medium"
        );
        assert_eq!(matrix.get("inspector").unwrap().model, "claude-sonnet-4-6");
    }

    #[test]
    fn should_identify_models_that_support_effort() {
        assert!(supports_effort(Some("gemini-3.6-flash-medium")));
        assert!(supports_effort(Some("gemini-3.1-pro-high")));
        assert!(supports_effort(None));

        assert!(!supports_effort(Some("claude-sonnet-4-6")));
        assert!(!supports_effort(Some("claude-opus-4-6-thinking")));
        assert!(!supports_effort(Some("gpt-4o")));
    }

    struct MockProvider {
        usage: Option<String>,
        models: Option<String>,
        ai_response: Option<String>,
    }

    impl ModelQuotaProvider for MockProvider {
        fn fetch_usage_output(&self, _bin_path: &str) -> Option<String> {
            self.usage.clone()
        }
        fn fetch_models_output(&self, _bin_path: &str) -> Option<String> {
            self.models.clone()
        }
        fn execute_classification_prompt(&self, _bin_path: &str, _prompt: &str) -> Option<String> {
            self.ai_response.clone()
        }
    }

    mod when_the_model_omits_optional_fields {
        use super::*;

        /// These matrices come back from an LLM, so a response that leaves out
        /// metadata must still be usable. Before the fields were defaulted, a
        /// missing `adversarial_pairing_active` made serde reject the whole
        /// response and resolution silently fell back to the default matrix.
        #[test]
        fn should_accept_a_response_without_adversarial_pairing_active() {
            let matrix = parse_ai_matrix_json(
                r#"{"assignments":{"smith":{"model":"m-1","effort":"high"}}}"#,
            )
            .expect("a response without the flag must still parse");

            assert_eq!(matrix.get("smith").unwrap().model, "m-1");
            assert!(!matrix.adversarial_pairing_active);
        }

        #[test]
        fn should_accept_a_persona_without_an_effort_value() {
            let matrix = parse_ai_matrix_json(
                r#"{"assignments":{"smith":{"model":"m-1"}},"adversarial_pairing_active":true}"#,
            )
            .expect("a persona without an effort must still parse");

            let cfg = matrix.get("smith").unwrap();
            assert_eq!(cfg.model, "m-1");
            assert_eq!(cfg.effort, "");
            assert!(matrix.adversarial_pairing_active);
        }

        /// The one field that stays required: an assignment-less matrix is useless.
        #[test]
        fn should_still_reject_a_response_with_no_assignments() {
            assert!(parse_ai_matrix_json(r#"{"adversarial_pairing_active":true}"#).is_none());
        }
    }

    #[test]
    fn should_resolve_matrix_via_noop_provider_without_error() {
        let temp_dir = tempfile::tempdir().unwrap();
        let matrix = resolve_or_reclassify_matrix(temp_dir.path(), "agy", &NoopModelQuotaProvider);
        assert!(matrix.assignments.is_empty());
    }

    #[test]
    fn should_reclassify_matrix_when_stale_model_detected() {
        let temp_dir = tempfile::tempdir().unwrap();
        let mut initial_matrix = PersonaMatrix::default();
        initial_matrix.assignments.insert(
            "smith".to_string(),
            PersonaModelConfig {
                model: "claude-opus-4-6-thinking".to_string(),
                effort: "high".to_string(),
            },
        );
        initial_matrix.write_to_file(temp_dir.path()).unwrap();

        let mock = MockProvider {
            usage: Some("Claude and GPT models\tWeekly Limit Remaining\t0%\t2026-08-18T22:43:50Z".to_string()),
            models: Some("gemini-3.6-flash   Gemini Flash".to_string()),
            ai_response: Some(r#"{"assignments":{"smith":{"model":"gemini-3.6-flash","effort":"medium"}},"adversarial_pairing_active":false}"#.to_string()),
        };

        let updated = resolve_or_reclassify_matrix(temp_dir.path(), "agy", &mock);
        assert_eq!(updated.get("smith").unwrap().model, "gemini-3.6-flash");
    }

    #[test]
    fn should_resolve_with_pre_fetched_usage() {
        let temp_dir = tempfile::tempdir().unwrap();
        let mock = MockProvider {
            usage: None,
            models: Some("gemini-3.7-flash   Gemini Flash".to_string()),
            ai_response: Some(r#"{"assignments":{"smith":{"model":"gemini-3.7-flash","effort":"medium"}},"adversarial_pairing_active":false}"#.to_string()),
        };

        let matrix = resolve_or_reclassify_matrix_with_usage(
            temp_dir.path(),
            "agy",
            &mock,
            Some("Gemini Models\tWeekly Limit Remaining\t80%\t2026-08-26T21:04:52Z"),
        );
        assert_eq!(matrix.get("smith").unwrap().model, "gemini-3.7-flash");
    }

    fn create_test_matrix(adversarial: bool) -> PersonaMatrix {
        let mut matrix = PersonaMatrix {
            adversarial_pairing_active: adversarial,
            ..Default::default()
        };
        for p in MANDATORY_PERSONAS {
            let model = if *p == "inspector" || *p == "auditor" || *p == "chief" {
                if adversarial {
                    "claude-sonnet-4-6"
                } else {
                    "gemini-3.7-flash"
                }
            } else {
                "gemini-3.7-flash"
            };
            matrix.assignments.insert(
                p.to_string(),
                PersonaModelConfig {
                    model: model.to_string(),
                    effort: "medium".to_string(),
                },
            );
        }
        matrix
    }

    #[test]
    fn should_parse_available_model_ids_and_compute_hash() {
        let output = "Fetching available models...\ngemini-3.7-flash-high\tGemini Flash\nclaude-sonnet-4-6\tClaude Sonnet\n";
        let ids = parse_available_model_ids(output);
        assert_eq!(ids, vec!["gemini-3.7-flash-high", "claude-sonnet-4-6"]);

        let hash1 = compute_catalog_hash(&ids);
        let hash2 = compute_catalog_hash(&[
            "claude-sonnet-4-6".to_string(),
            "gemini-3.7-flash-high".to_string(),
        ]);
        assert_eq!(hash1, hash2, "hash should be order-independent");
    }

    #[test]
    fn should_detect_stale_matrix_when_mandatory_personas_missing() {
        let mut incomplete_matrix = PersonaMatrix::default();
        incomplete_matrix.assignments.insert(
            "smith".to_string(),
            PersonaModelConfig {
                model: "gemini-3.7-flash".to_string(),
                effort: "medium".to_string(),
            },
        );
        assert!(!has_all_mandatory_personas(&incomplete_matrix));
        assert!(is_matrix_stale(
            &incomplete_matrix,
            "Gemini Models\tWeekly Limit Remaining\t80%\t2026-08-26T21:04:52Z"
        ));
    }

    #[test]
    fn should_detect_stale_matrix_when_assigned_model_disappears_or_catalog_changes() {
        let matrix = create_test_matrix(true);
        let catalog_current = vec![
            "gemini-3.7-flash".to_string(),
            "claude-sonnet-4-6".to_string(),
        ];
        assert!(!is_matrix_stale_against_catalog(&matrix, &catalog_current));

        // Model disappeared (e.g. claude removed)
        let catalog_deprecated = vec!["gemini-3.7-flash".to_string()];
        assert!(is_matrix_stale_against_catalog(
            &matrix,
            &catalog_deprecated
        ));

        // Catalog hash changed
        let mut matrix_with_hash = matrix.clone();
        matrix_with_hash.catalog_hash = Some(compute_catalog_hash(&catalog_current));
        assert!(!is_matrix_stale_against_catalog(
            &matrix_with_hash,
            &catalog_current
        ));

        let catalog_extended = vec![
            "gemini-3.7-flash".to_string(),
            "claude-sonnet-4-6".to_string(),
            "gpt-5".to_string(),
        ];
        assert!(is_matrix_stale_against_catalog(
            &matrix_with_hash,
            &catalog_extended
        ));
    }

    #[test]
    fn should_evaluate_is_matrix_stale_correctly() {
        let active_matrix = create_test_matrix(true);
        let usage_both_available = "Gemini Models\tWeekly Limit Remaining\t50%\t2026-08-26T21:04:52Z\nClaude and GPT models\tWeekly Limit Remaining\t50%\t2026-08-26T21:04:52Z";
        assert!(!is_matrix_stale(&active_matrix, usage_both_available));

        let usage_claude_exhausted = "Gemini Models\tWeekly Limit Remaining\t50%\t2026-08-26T21:04:52Z\nClaude and GPT models\tWeekly Limit Remaining\t0%\t2026-08-26T21:04:52Z";
        assert!(is_matrix_stale(&active_matrix, usage_claude_exhausted));

        let inactive_matrix = create_test_matrix(false);

        // When multiple categories are available, inactive matrix is stale (recovery)
        assert!(is_matrix_stale(&inactive_matrix, usage_both_available));

        // When only Gemini is available, inactive matrix is NOT stale (cannot do better)
        assert!(!is_matrix_stale(&inactive_matrix, usage_claude_exhausted));
    }

    #[test]
    fn should_reclassify_matrix_when_adversarial_recovery_is_possible() {
        let temp_dir = tempfile::tempdir().unwrap();
        let initial_matrix = create_test_matrix(false);
        initial_matrix.write_to_file(temp_dir.path()).unwrap();

        let mock = MockProvider {
            usage: Some("Gemini Models\tWeekly Limit Remaining\t50%\t2026-08-26T21:04:52Z\nClaude and GPT models\tWeekly Limit Remaining\t50%\t2026-08-26T21:04:52Z".to_string()),
            models: Some("gemini-3.7-flash   Gemini Flash\nclaude-sonnet-4-6   Claude Sonnet".to_string()),
            ai_response: Some(r#"{"assignments":{"smith":{"model":"gemini-3.7-flash","effort":"medium"},"inspector":{"model":"claude-sonnet-4-6","effort":"high"},"auditor":{"model":"claude-sonnet-4-6","effort":"high"},"chief":{"model":"claude-sonnet-4-6","effort":"high"},"analyst":{"model":"gemini-3.7-flash","effort":"high"},"planner":{"model":"gemini-3.7-flash","effort":"high"},"foreman":{"model":"gemini-3.7-flash","effort":"medium"},"integrator":{"model":"gemini-3.7-flash","effort":"medium"}},"adversarial_pairing_active":true}"#.to_string()),
        };

        let updated = resolve_or_reclassify_matrix(temp_dir.path(), "agy", &mock);
        assert!(updated.adversarial_pairing_active);
        assert_eq!(updated.get("inspector").unwrap().model, "claude-sonnet-4-6");
        assert!(updated.catalog_hash.is_some());
    }

    #[test]
    fn should_reclassify_matrix_when_assigned_model_missing_from_catalog() {
        let temp_dir = tempfile::tempdir().unwrap();
        let initial_matrix = create_test_matrix(true);
        // initial_matrix has claude-sonnet-4-6 for inspector
        initial_matrix.write_to_file(temp_dir.path()).unwrap();

        // The mock catalog only has gemini models (claude was removed)
        let mock = MockProvider {
            usage: Some("Gemini Models\tWeekly Limit Remaining\t80%\t2026-08-26T21:04:52Z".to_string()),
            models: Some("gemini-3.7-flash   Gemini Flash".to_string()),
            ai_response: Some(r#"{"assignments":{"smith":{"model":"gemini-3.7-flash","effort":"medium"},"inspector":{"model":"gemini-3.7-flash","effort":"high"},"auditor":{"model":"gemini-3.7-flash","effort":"high"},"chief":{"model":"gemini-3.7-flash","effort":"high"},"analyst":{"model":"gemini-3.7-flash","effort":"high"},"planner":{"model":"gemini-3.7-flash","effort":"high"},"foreman":{"model":"gemini-3.7-flash","effort":"medium"},"integrator":{"model":"gemini-3.7-flash","effort":"medium"}},"adversarial_pairing_active":false}"#.to_string()),
        };

        let updated = resolve_or_reclassify_matrix(temp_dir.path(), "agy", &mock);
        assert_eq!(updated.get("inspector").unwrap().model, "gemini-3.7-flash");
        assert!(!updated.adversarial_pairing_active);
    }

    #[test]
    fn should_reclassify_matrix_when_catalog_hash_drift_detected() {
        let temp_dir = tempfile::tempdir().unwrap();
        let mut initial_matrix = create_test_matrix(false);
        // Set an old catalog hash (e.g. from when only gemini-3.7-flash was available)
        initial_matrix.catalog_hash = Some(compute_catalog_hash(&["gemini-3.7-flash".to_string()]));
        initial_matrix.write_to_file(temp_dir.path()).unwrap();

        // New models catalog appeared with claude-opus-4-6
        let mock = MockProvider {
            usage: Some("Gemini Models\tWeekly Limit Remaining\t80%\t2026-08-26T21:04:52Z\nClaude and GPT models\tWeekly Limit Remaining\t80%\t2026-08-26T21:04:52Z".to_string()),
            models: Some("gemini-3.7-flash   Gemini Flash\nclaude-opus-4-6   Claude Opus".to_string()),
            ai_response: Some(r#"{"assignments":{"smith":{"model":"gemini-3.7-flash","effort":"medium"},"inspector":{"model":"claude-opus-4-6","effort":"high"},"auditor":{"model":"claude-opus-4-6","effort":"high"},"chief":{"model":"claude-opus-4-6","effort":"high"},"analyst":{"model":"gemini-3.7-flash","effort":"high"},"planner":{"model":"gemini-3.7-flash","effort":"high"},"foreman":{"model":"gemini-3.7-flash","effort":"medium"},"integrator":{"model":"gemini-3.7-flash","effort":"medium"}},"adversarial_pairing_active":true}"#.to_string()),
        };

        let updated = resolve_or_reclassify_matrix(temp_dir.path(), "agy", &mock);
        assert_eq!(updated.get("inspector").unwrap().model, "claude-opus-4-6");
        assert!(updated.adversarial_pairing_active);
    }

    #[test]
    fn should_parse_reset_time_epoch_and_compute_earliest_reset() {
        assert_eq!(
            parse_reset_time_epoch("2026-08-18T20:37:06Z"),
            Some(1787085426)
        );
        assert_eq!(
            parse_reset_time_epoch("2026-08-18T22:37:06+02:00"),
            Some(1787085426)
        );
        assert_eq!(
            parse_reset_time_epoch("1787085426"),
            Some(1787085426)
        );
        assert_eq!(parse_reset_time_epoch("invalid-time"), None);

        let quotas = vec![
            ModelQuotaInfo {
                category: "Gemini Models".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(50),
                is_exhausted: false,
                reset_time: Some("2026-08-18T20:37:06Z".to_string()),
            },
            ModelQuotaInfo {
                category: "Claude and GPT models".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(0),
                is_exhausted: true,
                reset_time: Some("2026-08-18T22:37:06Z".to_string()),
            },
            ModelQuotaInfo {
                category: "Gemini 4 Argon".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(0),
                is_exhausted: true,
                reset_time: None,
            },
        ];
        assert_eq!(compute_next_earliest_reset(&quotas), Some(1787085426));
    }

    #[test]
    fn should_evaluate_quota_cache_staleness_and_exhaustion() {
        // Empty cache is stale
        let empty_cache = QuotaCache::default();
        assert!(is_quota_cache_stale(&empty_cache, 1000, 300));
        assert!(!are_all_quotas_exhausted(&empty_cache.quotas));

        let quotas = vec![
            ModelQuotaInfo {
                category: "Gemini Models".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(50),
                is_exhausted: false,
                reset_time: Some("2026-08-18T20:37:06Z".to_string()), // 1787085426
            },
            ModelQuotaInfo {
                category: "Claude and GPT models".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(0),
                is_exhausted: true,
                reset_time: Some("2026-08-18T22:37:06Z".to_string()), // 1787092626
            },
        ];

        // Last fetched at 1787080000, TTL 300s, next reset at 1787085426
        let cache = QuotaCache::new(1787080000, quotas.clone());
        assert_eq!(cache.next_earliest_reset, Some(1787085426));

        // When unexpired TTL and before reset timestamp -> NOT stale
        assert!(!is_quota_cache_stale(&cache, 1787080100, 300));

        // When TTL expired (1787080000 + 300 = 1787080300) -> stale
        assert!(is_quota_cache_stale(&cache, 1787080350, 300));

        // When reset timestamp elapsed (now >= 1787085426) even with large TTL -> stale
        assert!(is_quota_cache_stale(&cache, 1787085426, 100000));
        assert!(is_quota_cache_stale(&cache, 1787085430, 100000));

        // Check global exhaustion
        assert!(!are_all_quotas_exhausted(&quotas));
        let exhausted_quotas = vec![
            ModelQuotaInfo {
                category: "Gemini Models".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(0),
                is_exhausted: true,
                reset_time: None,
            },
            ModelQuotaInfo {
                category: "Claude and GPT models".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(0),
                is_exhausted: true,
                reset_time: None,
            },
        ];
        assert!(are_all_quotas_exhausted(&exhausted_quotas));
    }

    #[test]
    fn should_isolate_submodel_argon_and_version_specific_tiers() {
        // BDD 1: Argon 0% and Gemini Models 50%
        let usage = vec![
            ModelQuotaInfo {
                category: "Gemini Models".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(50),
                is_exhausted: false,
                reset_time: None,
            },
            ModelQuotaInfo {
                category: "Gemini 4 Argon".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(0),
                is_exhausted: true,
                reset_time: None,
            },
        ];

        // Baseline model should NOT be exhausted
        assert!(!is_model_exhausted("gemini-3.8-flash-medium", &usage));
        assert!(!is_model_exhausted("gemini-3.7-flash", &usage));

        // Argon model MUST be exhausted
        assert!(is_model_exhausted("gemini-4-argon", &usage));
        assert!(is_model_exhausted("gemini-4-argon-preview", &usage));

        // Claude version-specific isolation
        let claude_version_usage = vec![ModelQuotaInfo {
            category: "claude-opus-5-5".to_string(),
            limit_type: "Weekly".to_string(),
            percentage_remaining: Some(0),
            is_exhausted: true,
            reset_time: None,
        }];
        assert!(!is_model_exhausted("claude-sonnet-5-5", &claude_version_usage));
        assert!(!is_model_exhausted("claude-opus-4-6", &claude_version_usage));
        assert!(is_model_exhausted("claude-opus-5-5", &claude_version_usage));

        // GPT version-specific isolation
        let gpt_version_usage = vec![ModelQuotaInfo {
            category: "gpt-oss-120b".to_string(),
            limit_type: "Weekly".to_string(),
            percentage_remaining: Some(0),
            is_exhausted: true,
            reset_time: None,
        }];
        assert!(!is_model_exhausted("gpt-4o", &gpt_version_usage));
        assert!(is_model_exhausted("gpt-oss-120b", &gpt_version_usage));

        // Broad category backwards compatibility
        let broad_usage = vec![ModelQuotaInfo {
            category: "Claude and GPT models".to_string(),
            limit_type: "Weekly".to_string(),
            percentage_remaining: Some(0),
            is_exhausted: true,
            reset_time: None,
        }];
        assert!(is_model_exhausted("claude-sonnet-4-6", &broad_usage));
        assert!(is_model_exhausted("gpt-4o", &broad_usage));
        assert!(!is_model_exhausted("gemini-3.8-flash-medium", &broad_usage));
    }
}

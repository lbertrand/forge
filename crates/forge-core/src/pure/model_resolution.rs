pub mod matrix;
pub mod quota;

pub use matrix::*;
pub use quota::*;

/// Trait abstraction for retrieving model quota status and running classification prompts.
pub trait ModelQuotaProvider: Send + Sync {
    fn fetch_usage_output(&self, bin_path: &str) -> Option<String>;
    fn fetch_models_output(&self, bin_path: &str) -> Option<String>;
    fn execute_classification_prompt(&self, bin_path: &str, prompt: &str) -> Option<String>;
}

pub use crate::model_resolution_cli::CLIModelQuotaProvider;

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
    let effective_usage = if let Some(ref usage) = usage_output {
        let mut quotas = parse_usage_output(usage);
        if let Some(disk_cache) = QuotaCache::read_from_file(runtime_dir) {
            for dq in disk_cache.quotas {
                if dq.is_exhausted {
                    for q in &mut quotas {
                        if q.category.eq_ignore_ascii_case(&dq.category) {
                            q.is_exhausted = true;
                            q.percentage_remaining = Some(0);
                        }
                    }
                }
            }
        }
        let now_epoch = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let cache = QuotaCache::new(now_epoch, quotas.clone());
        let _ = cache.write_to_file(runtime_dir);
        let formatted = quotas
            .iter()
            .map(|q| {
                format!(
                    "{}\t{}\t{}\t{}",
                    q.category,
                    q.limit_type,
                    if q.is_exhausted {
                        "0%".to_string()
                    } else {
                        q.percentage_remaining
                            .map_or("100%".to_string(), |p| format!("{p}%"))
                    },
                    q.reset_time.as_deref().unwrap_or("")
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        Some(formatted)
    } else {
        None
    };
    resolve_or_reclassify_matrix_with_usage(
        runtime_dir,
        provider_bin,
        quota_provider,
        effective_usage.as_deref().or(usage_output.as_deref()),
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
    let synthetic_usage = if usage_output.is_none() {
        QuotaCache::read_from_file(runtime_dir).map(|cache| {
            cache
                .quotas
                .iter()
                .map(|q| {
                    format!(
                        "{}\t{}\t{}\t{}",
                        q.category,
                        q.limit_type,
                        if q.is_exhausted { "0%" } else { "100%" },
                        q.reset_time.as_deref().unwrap_or("")
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
    } else {
        None
    };
    let effective_usage = usage_output.or(synthetic_usage.as_deref());

    if let Some(models_output) = quota_provider.fetch_models_output(provider_bin) {
        let available_ids = parse_available_model_ids(&models_output);
        let catalog_hash = compute_catalog_hash(&available_ids);

        // If we had a cached matrix, check if it's still fresh against the catalog and usage
        if let Some(m) = cached_matrix.as_ref() {
            let is_stale = !has_all_mandatory_personas(m)
                || is_matrix_stale_against_catalog(m, &available_ids)
                || effective_usage.is_some_and(|usage| is_matrix_stale(m, usage));
            if !is_stale {
                return m.clone();
            }
        }

        let prompt = build_classification_prompt(&models_output, effective_usage);
        let response_json = quota_provider.execute_classification_prompt(provider_bin, &prompt);
        let new_matrix = response_json.as_deref().and_then(parse_ai_matrix_json);
        if let Some(mut matrix) = new_matrix.filter(|m| !m.assignments.is_empty()) {
            matrix.catalog_hash = Some(catalog_hash);
            let _ = matrix.write_to_file(runtime_dir);
            return matrix;
        }

        if response_json.is_none() {
            let parsed_quotas = effective_usage.map(parse_usage_output).unwrap_or_default();
            if let Some(mut matrix) = derive_persona_matrix(&available_ids, &parsed_quotas) {
                matrix.catalog_hash = Some(catalog_hash);
                let _ = matrix.write_to_file(runtime_dir);
                return matrix;
            }
        }
    } else if let Some(m) = cached_matrix.as_ref() {
        let is_stale = !has_all_mandatory_personas(m)
            || effective_usage.is_some_and(|usage| is_matrix_stale(m, usage));
        if !is_stale {
            return m.clone();
        }
    }

    cached_matrix.unwrap_or_default()
}

#[cfg(test)]
#[path = "model_resolution_tests.rs"]
mod tests;

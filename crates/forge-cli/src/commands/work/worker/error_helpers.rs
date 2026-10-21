use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::TaskPulsePaths;
use anyhow::Result;

pub fn invalidate_persona_matrix(runtime_dir: &std::path::Path) -> std::io::Result<()> {
    let path = runtime_dir.join("persona_matrix.json");
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

pub(crate) fn is_quota_exhaustion_or_rate_limit(error: &anyhow::Error) -> bool {
    let lower = error.to_string().to_lowercase();
    forge_core::pure::error_classification::contains_status_code(&lower, "429")
        || lower.contains("rate limit")
        || lower.contains("quota")
        || forge_core::pure::error_classification::is_fatal_quota_error(&lower)
}

pub(crate) fn handle_quota_exhaustion_invalidation(
    paths: &TaskPulsePaths<'_>,
    agent_name: &str,
    error: &anyhow::Error,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<bool> {
    let root = forge_core::workspace_manager::WorkspaceManager::find_forge_root_from(paths.cwd)
        .unwrap_or_else(|| paths.cwd.to_path_buf());
    let runtime_dir = root.join("forge/_runtime");

    let matrix = forge_core::pure::model_resolution::PersonaMatrix::read_from_file(&runtime_dir);
    let failing_model = matrix
        .as_ref()
        .and_then(|m| m.get(agent_name).map(|c| c.model.clone()));
    let _ = invalidate_persona_matrix(&runtime_dir);

    let mut cache =
        forge_core::pure::model_resolution::quota::QuotaCache::read_from_file(&runtime_dir)
            .unwrap_or_default();

    let target_model = failing_model.or_else(|| {
        cache.quotas.iter().find_map(|q| {
            if error
                .to_string()
                .to_lowercase()
                .contains(&q.category.to_lowercase())
            {
                Some(q.category.clone())
            } else {
                None
            }
        })
    });

    if let Some(model) = target_model {
        let mut matched = false;
        for q in &mut cache.quotas {
            if forge_core::pure::model_resolution::quota::model_matches_category(
                &model,
                &q.category,
            ) || q.category.eq_ignore_ascii_case(&model)
            {
                q.is_exhausted = true;
                q.percentage_remaining = Some(0);
                matched = true;
            }
        }
        if !matched {
            cache
                .quotas
                .push(forge_core::pure::model_resolution::quota::ModelQuotaInfo {
                    category: model,
                    limit_type: "RateLimit".to_string(),
                    percentage_remaining: Some(0),
                    is_exhausted: true,
                    reset_time: None,
                });
        }
        cache.next_earliest_reset =
            forge_core::pure::model_resolution::quota::compute_next_earliest_reset(&cache.quotas);
        let _ = cache.write_to_file(&runtime_dir);
    }

    if forge_core::pure::model_resolution::quota::are_all_quotas_exhausted(&cache.quotas) {
        let reset_str = cache
            .next_earliest_reset
            .map(|e| e.to_string())
            .or_else(|| {
                cache
                    .quotas
                    .iter()
                    .filter_map(|q| q.reset_time.clone())
                    .min()
            })
            .unwrap_or_else(|| "unknown".to_string());
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] All model quota categories are exhausted (0% remaining). Earliest reset timestamp: {}. Halting cleanly without prompt.",
            timestamp(),
            paths.global_id,
            reset_str
        ));
        return Ok(true);
    }
    Ok(false)
}

pub fn reclassify_with_notification(
    runtime_dir: &std::path::Path,
    bin_path: &str,
    quota_provider: &dyn forge_core::pure::model_resolution::ModelQuotaProvider,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<Option<forge_core::pure::model_resolution::PersonaMatrix>> {
    let old_matrix = forge_core::pure::model_resolution::PersonaMatrix::read_from_file(runtime_dir);
    let new_matrix = forge_core::pure::model_resolution::resolve_or_reclassify_matrix(
        runtime_dir,
        bin_path,
        quota_provider,
    );
    if !new_matrix.assignments.is_empty() {
        for (persona, config) in &new_matrix.assignments {
            let changed = old_matrix
                .as_ref()
                .and_then(|m| m.get(persona))
                .map(|c| &c.model)
                != Some(&config.model);
            if changed {
                let _ = tx.send(format!(
                    "[{}] [GOVERNOR] Reassigned persona '{}' to model '{}'.",
                    timestamp(),
                    persona,
                    config.model
                ));
            }
        }
        Ok(Some(new_matrix))
    } else {
        Ok(None)
    }
}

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

#[cfg(test)]
#[path = "model_resolution_tests.rs"]
mod tests;

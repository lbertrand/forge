use anyhow::Result;
use std::path::Path;
use std::process::Stdio;

use super::{AgentExecutor, AgentProcess, CLIProvider, SpawnConfig};

pub struct RealExecutor;

impl RealExecutor {
    pub(crate) fn is_test_context() -> bool {
        #[cfg(test)]
        {
            true
        }
        #[cfg(not(test))]
        {
            std::env::var("FORGE_TEST_CONTEXT").is_ok()
                || std::env::var("CARGO_TARGET_TMPDIR").is_ok()
                || std::env::current_exe()
                    .map(|p| {
                        let path_str = p.to_string_lossy();
                        path_str.contains("/deps/") || path_str.contains("test")
                    })
                    .unwrap_or(false)
        }
    }

    pub fn check_isolation(project_root: &Path) -> Result<()> {
        if !Self::is_test_context() {
            return Ok(());
        }

        if let Ok(exe) = std::env::current_exe() {
            let mut curr = exe.parent();
            let mut prod_root = None;
            while let Some(path) = curr {
                if path.join(".git").exists() || path.join("Cargo.toml").exists() {
                    prod_root = Some(path.to_path_buf());
                    break;
                }
                curr = path.parent();
            }

            if let Some(prod_root) = prod_root {
                let canon_prod_root = prod_root.canonicalize().unwrap_or(prod_root);

                let verify_path = |p: &Path| -> Result<()> {
                    let canon_path = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
                    if canon_path == canon_prod_root || canon_path.starts_with(&canon_prod_root) {
                        let temp_dir = std::env::temp_dir()
                            .canonicalize()
                            .unwrap_or_else(|_| std::env::temp_dir());

                        // Allow if it's in a temp dir OR if we are explicitly forcing this workspace
                        // or if it's the known Forge runtime directory.
                        let is_in_temp = canon_path.starts_with(&temp_dir);
                        let is_forced = std::env::var("FORGE_FORCE_WORKSPACE").is_ok();
                        let is_runtime = canon_path
                            .starts_with(canon_prod_root.join("forge/_runtime/workspaces"));

                        if !is_in_temp && !is_forced && !is_runtime {
                            return Err(anyhow::anyhow!(
                                "Test isolation violation: FORGE_ROOT ({:?}) is not isolated from production root ({:?})",
                                canon_path,
                                canon_prod_root
                            ));
                        }
                    }
                    Ok(())
                };

                verify_path(project_root)?;

                if let Ok(forge_root_env) = std::env::var("FORGE_ROOT") {
                    verify_path(Path::new(&forge_root_env))?;
                }
            }
        }

        Ok(())
    }
}

impl AgentExecutor for RealExecutor {
    fn args(&self, config: &SpawnConfig<'_>) -> Vec<String> {
        let provider = CLIProvider::discover();
        let mut args = Vec::new();

        if !config.is_interactive {
            args.push("--log-file".to_string());
            args.push("/dev/stderr".to_string());
        }

        args.push("--add-dir".to_string());
        args.push(config.workspace_path.to_str().unwrap().to_string());

        let runtime_dir = config.project_root.join("forge/_runtime");
        let mut matrix =
            forge_core::pure::model_resolution::PersonaMatrix::read_from_file(&runtime_dir);

        let usage_output_str = std::process::Command::new(provider.bin_path())
            .arg("--log-file")
            .arg("/dev/stderr")
            .arg("--dangerously-skip-permissions")
            .arg("--print")
            .arg("/usage")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string());

        let needs_reclassification = match (&matrix, &usage_output_str) {
            (Some(m), Some(usage)) => {
                forge_core::pure::model_resolution::matrix_has_exhausted_models(m, usage)
            }
            _ => matrix.is_none(),
        };

        if needs_reclassification {
            if let Ok(output) = std::process::Command::new(provider.bin_path())
                .arg("models")
                .output()
            {
                let output_str = String::from_utf8_lossy(&output.stdout);
                let prompt = forge_core::pure::model_resolution::build_classification_prompt(
                    &output_str,
                    usage_output_str.as_deref(),
                );
                if let Ok(res) = std::process::Command::new(provider.bin_path())
                    .arg("--log-file")
                    .arg("/dev/stderr")
                    .arg("--dangerously-skip-permissions")
                    .arg("--print")
                    .arg(&prompt)
                    .output()
                {
                    let stdout_str = String::from_utf8_lossy(&res.stdout);
                    if let Some(new_matrix) =
                        forge_core::pure::model_resolution::parse_ai_matrix_json(&stdout_str)
                    {
                        let _ = new_matrix.write_to_file(&runtime_dir);
                        matrix = Some(new_matrix);
                    }
                }
            }
        }

        let resolved_model = config.model.or_else(|| {
            matrix
                .as_ref()
                .and_then(|m| m.get(config.persona_name))
                .map(|c| c.model.as_str())
        });

        if let Some(model) = resolved_model {
            args.push("--model".to_string());
            args.push(model.to_string());
        }
        if config.is_interactive {
            args.push("--prompt-interactive".to_string());
            args.push(config.build_prompt(&provider));
        } else {
            args.push("--dangerously-skip-permissions".to_string());
            if let Ok(timeout) = std::env::var("FORGE_PRINT_TIMEOUT") {
                args.push("--print-timeout".to_string());
                args.push(timeout);
            } else {
                let minutes = config.timeout_minutes.unwrap_or(60);
                args.push("--print-timeout".to_string());
                args.push(format!("{}m", minutes));
            }
            args.push("--print".to_string());
            args.push(config.build_prompt(&provider));
        }
        args
    }

    async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
        Self::check_isolation(config.project_root)?;

        let provider = CLIProvider::discover();

        let args = self.args(&config);

        if config.is_interactive {
            let mut std_cmd = std::process::Command::new(provider.bin_path());
            std_cmd
                .current_dir(config.workspace_path)
                .args(&args)
                .env("FORGE_AGENT_ROLE", config.persona_name.to_uppercase())
                .env("FORGE_ROOT", config.project_root)
                .stdin(std::process::Stdio::inherit())
                .stdout(std::process::Stdio::inherit())
                .stderr(std::process::Stdio::inherit());

            if let Ok(home) = std::env::var("HOME") {
                let gemini_dir = std::path::Path::new(&home).join(".gemini/antigravity-cli");
                std_cmd.env("GEMINI_DIR", gemini_dir);
            }

            if let Some(gid) = config.global_id {
                std_cmd.env("FORGE_TASK_SCOPE", gid).env("FORGE_GLOBAL_ID", gid);
            }

            if let Ok(model) = std::env::var("FORGE_MODEL") {
                std_cmd.env("ANTIGRAVITY_MODEL", &model);
            }

            let (tx, rx) = tokio::sync::oneshot::channel();
            let status = std_cmd.status().map_err(|e| anyhow::anyhow!(e));
            let _ = tx.send(status);

            return Ok(AgentProcess {
                stdout: None,
                stderr: None,
                exit_status: rx,
                pgid: None,
            });
        }

        let mut cmd = tokio::process::Command::new(provider.bin_path());
        #[cfg(unix)]
        cmd.process_group(0);

        cmd.kill_on_drop(true)
            .current_dir(config.workspace_path)
            .env("FORGE_AGENT_ROLE", config.persona_name.to_uppercase())
            .env("FORGE_ROOT", config.project_root);

        if let Ok(home) = std::env::var("HOME") {
            let gemini_dir = std::path::Path::new(&home).join(".gemini/antigravity-cli");
            cmd.env("GEMINI_DIR", gemini_dir);
        }

        if let Some(gid) = config.global_id {
            cmd.env("FORGE_TASK_SCOPE", gid).env("FORGE_GLOBAL_ID", gid);
        }

        if let Ok(model) = std::env::var("FORGE_MODEL") {
            cmd.env("ANTIGRAVITY_MODEL", &model);
        }

        cmd.args(&args);
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = cmd.spawn()?;
        let pgid = child.id().map(|id| id as i32);

        if let Some(mut stdin) = child.stdin.take() {
            tokio::spawn(async move {
                use tokio::io::AsyncWriteExt;
                let _ = stdin.shutdown().await;
            });
        }

        let stdout = child.stdout.take().map(|s| {
            Box::new(tokio::io::BufReader::new(s))
                as Box<dyn tokio::io::AsyncBufRead + Unpin + Send>
        });
        let stderr = child.stderr.take().map(|s| {
            Box::new(tokio::io::BufReader::new(s))
                as Box<dyn tokio::io::AsyncBufRead + Unpin + Send>
        });

        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            let res = child.wait().await.map_err(|e| anyhow::anyhow!(e));
            let _ = tx.send(res);
        });

        Ok(AgentProcess {
            stdout,
            stderr,
            exit_status: rx,
            pgid,
        })
    }
}

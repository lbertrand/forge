use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CLIProvider {
    bin: String,
}

impl CLIProvider {
    #[cfg(test)]
    pub(crate) fn new(bin: String) -> Self {
        Self { bin }
    }

    pub fn discover() -> Self {
        if let Ok(force) = std::env::var("FORGE_FORCE_CLI") {
            match force.to_lowercase().as_str() {
                "agy" | "antigravity" => {
                    let bin =
                        std::env::var("FORGE_AGY_BINARY").unwrap_or_else(|_| "agy".to_string());
                    return CLIProvider { bin };
                }
                _ => {}
            }
        }

        if let Ok(bin) = std::env::var("FORGE_AGY_BINARY")
            && !bin.is_empty()
        {
            return CLIProvider { bin };
        }

        if is_in_path("agy") {
            return CLIProvider {
                bin: "agy".to_string(),
            };
        }

        CLIProvider {
            bin: "agy".to_string(),
        }
    }

    pub fn bin_path(&self) -> &str {
        &self.bin
    }

    pub fn format_file_ref(&self, path: &str) -> String {
        let name = std::path::Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(path);
        format!("[{}](./{})", name, path)
    }
}

pub(crate) fn is_in_path(cmd: &str) -> bool {
    if let Ok(paths) = std::env::var("PATH") {
        for path in std::env::split_paths(&paths) {
            let exe_path = path.join(cmd);
            if exe_path.is_file() {
                return true;
            }
            #[cfg(windows)]
            {
                let exe_path_exe = exe_path.with_extension("exe");
                let exe_path_cmd = exe_path.with_extension("cmd");
                let exe_path_bat = exe_path.with_extension("bat");
                if exe_path_exe.is_file() || exe_path_cmd.is_file() || exe_path_bat.is_file() {
                    return true;
                }
            }
        }
    }
    false
}

#[derive(Debug, Clone)]
pub struct SpawnConfig<'a> {
    pub project_root: &'a Path,
    pub workspace_path: &'a Path,
    pub task_id: Option<&'a str>,
    pub blueprint_id: Option<&'a str>,
    pub specification_id: Option<&'a str>,
    pub global_id: Option<&'a str>,
    pub persona_name: &'a str,
    pub is_interactive: bool,
    pub extra_instruction: Option<&'a str>,
    pub timeout_minutes: Option<u64>,
}

impl<'a> SpawnConfig<'a> {
    pub fn build_prompt(&self, provider: &CLIProvider) -> String {
        let rel_agent_md = format!("forge/assets/agents/{}.md", self.persona_name);
        let path_in_workspace = self.workspace_path.join(&rel_agent_md);
        let path_in_project = self.project_root.join(&rel_agent_md);

        let agent_ref = if path_in_workspace.exists() || path_in_project.exists() {
            provider.format_file_ref(&rel_agent_md)
        } else {
            // Fallback to embedded storage
            forge_core::assets::AssetManager::get_persona(self.persona_name)
                .unwrap_or_else(|| provider.format_file_ref(&rel_agent_md))
        };

        // Generate ephemeral context content for the prompt
        let mut context_content = String::new();

        if self.task_id.is_some()
            || self.blueprint_id.is_some()
            || self.specification_id.is_some()
            || self.global_id.is_some()
        {
            context_content.push_str("# FORGE OPERATIONAL CONTEXT\n\n## Identifiers\n");
            if let Some(id) = self.task_id {
                context_content.push_str(&format!("task_id: {}\n", id));
            }
            if let Some(id) = self.blueprint_id {
                context_content.push_str(&format!("blueprint_id: {}\n", id));
            }
            if let Some(id) = self.specification_id {
                context_content.push_str(&format!("specification_id: {}\n", id));
            }
            if let Some(id) = self.global_id {
                context_content.push_str(&format!("global_id: {}\n", id));
            }
        }

        context_content.push_str("\n## Execution Mode\n");
        if self.is_interactive {
            context_content.push_str("INTERACTIVE: YES\n- You MUST engage the Director for approval via `ask_user`.\n- You SHALL NOT apply plans autonomously.\n");
        } else {
            context_content.push_str("INTERACTIVE: NO (Autonomous Recovery / Batch Mode)\n- You SHALL NOT use `ask_user`.\n- You MUST apply plans and state transitions autonomously.\n- You MUST NOT yield or end your turn to wait for background tasks. If you launch a background task (e.g., cargo test or quality gates), you MUST poll its status using `manage_task` with action `status` in a loop until it is COMPLETED before proceeding to final transition or yield.\n");
        }

        if let Some(extra) = self.extra_instruction {
            format!(
                "{} | ADDITIONAL INSTRUCTION: {}\n\n{}",
                agent_ref, extra, context_content
            )
        } else {
            format!("{}\n\n{}", agent_ref, context_content)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod when_building_prompt {
        use super::*;
        use tempfile::tempdir;

        fn create_test_config(path: &Path) -> SpawnConfig<'_> {
            SpawnConfig {
                project_root: path,
                workspace_path: path,
                task_id: Some("T01"),
                global_id: Some("S0001-B001-T01"),
                specification_id: Some("S0001"),
                blueprint_id: Some("B001"),
                persona_name: "smith",
                is_interactive: false,
                extra_instruction: None,
                timeout_minutes: None,
            }
        }

        #[test]
        fn should_use_relative_paths_for_antigravity_provider() {
            let provider = CLIProvider::new("agy".to_string());
            assert_eq!(
                provider.format_file_ref("forge/protocol.md"),
                "[protocol.md](./forge/protocol.md)"
            );
        }

        #[test]
        fn should_inject_relative_file_references_for_persona_only() {
            let temp_dir = tempdir().unwrap();
            let project_path = temp_dir.path();
            let config = create_test_config(project_path);

            // Write the persona file so it exists on disk
            let agent_dir = project_path.join("forge/assets/agents");
            std::fs::create_dir_all(&agent_dir).unwrap();
            std::fs::write(agent_dir.join("smith.md"), "# SMITH").unwrap();

            // Antigravity provider
            let antigravity_provider = CLIProvider::new("agy".to_string());
            let antigravity_prompt = config.build_prompt(&antigravity_provider);
            assert!(antigravity_prompt.contains("[smith.md](./forge/assets/agents/smith.md)"));
            assert!(!antigravity_prompt.contains("forge/registry/vision.md"));
            assert!(!antigravity_prompt.contains("forge/protocol.md"));
            assert!(!antigravity_prompt.contains("forge/assets/protocol.md"));
        }

        #[test]
        fn should_contain_only_persona_reference_and_ephemeral_context() {
            let temp_dir = tempdir().unwrap();
            let project_path = temp_dir.path();
            let config = create_test_config(project_path);

            // Write the persona file so it exists on disk
            let agent_dir = project_path.join("forge/assets/agents");
            std::fs::create_dir_all(&agent_dir).unwrap();
            std::fs::write(agent_dir.join("smith.md"), "# SMITH").unwrap();

            let provider = CLIProvider::new("agy".to_string());
            let prompt = config.build_prompt(&provider);

            // Output contains persona reference
            assert!(prompt.starts_with("[smith.md](./forge/assets/agents/smith.md)"));

            // Output does not contain any file references other than persona reference
            assert!(!prompt.contains("forge/registry/vision.md"));
            assert!(!prompt.contains("forge/protocol.md"));
            assert!(!prompt.contains("forge/assets/protocol.md"));

            // Output does not contain the legacy MCP tools note
            assert!(!prompt.contains("Use the furnace MCP server tools"));

            // Verify full structure matches expected format exactly:
            // "<persona_ref>\n\n<context_content>"
            let expected_suffix = "\n\n# FORGE OPERATIONAL CONTEXT\n\n## Identifiers\ntask_id: T01\nblueprint_id: B001\nspecification_id: S0001\nglobal_id: S0001-B001-T01\n\n## Execution Mode\nINTERACTIVE: NO (Autonomous Recovery / Batch Mode)\n- You SHALL NOT use `ask_user`.\n- You MUST apply plans and state transitions autonomously.\n- You MUST NOT yield or end your turn to wait for background tasks. If you launch a background task (e.g., cargo test or quality gates), you MUST poll its status using `manage_task` with action `status` in a loop until it is COMPLETED before proceeding to final transition or yield.\n";
            assert_eq!(
                prompt,
                format!("[smith.md](./forge/assets/agents/smith.md){}", expected_suffix)
            );
        }

        #[test]
        fn should_fallback_to_embedded_persona_when_file_is_missing() {
            let temp_dir = tempdir().unwrap();
            let project_path = temp_dir.path();
            let config = create_test_config(project_path);

            // Do NOT write the persona file to disk - it is missing

            let provider = CLIProvider::new("agy".to_string());
            let prompt = config.build_prompt(&provider);

            // Verify that the prompt starts with the embedded persona content
            assert!(prompt.starts_with("# ROLE: SMITH (Builder)"));
            assert!(prompt.contains("# FORGE OPERATIONAL CONTEXT"));
        }
    }
}

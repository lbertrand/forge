use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CLIProvider {
    Antigravity(String),
    Gemini(String),
}

impl CLIProvider {
    pub fn discover() -> Self {
        if let Ok(force) = std::env::var("FORGE_FORCE_CLI") {
            match force.to_lowercase().as_str() {
                "agy" | "antigravity" => {
                    let bin =
                        std::env::var("FORGE_AGY_BINARY").unwrap_or_else(|_| "agy".to_string());
                    return CLIProvider::Antigravity(bin);
                }
                "gemini" => {
                    let bin = std::env::var("FORGE_GEMINI_BINARY")
                        .unwrap_or_else(|_| "gemini".to_string());
                    return CLIProvider::Gemini(bin);
                }
                _ => {}
            }
        }

        if let Ok(bin) = std::env::var("FORGE_AGY_BINARY")
            && !bin.is_empty()
        {
            return CLIProvider::Antigravity(bin);
        }

        if is_in_path("agy") {
            return CLIProvider::Antigravity("agy".to_string());
        }

        if let Ok(bin) = std::env::var("FORGE_GEMINI_BINARY")
            && !bin.is_empty()
        {
            return CLIProvider::Gemini(bin);
        }

        CLIProvider::Gemini("gemini".to_string())
    }

    pub fn bin_path(&self) -> &str {
        match self {
            CLIProvider::Antigravity(path) => path,
            CLIProvider::Gemini(path) => path,
        }
    }

    pub fn format_file_ref(&self, path: &str) -> String {
        match self {
            CLIProvider::Antigravity(_) => format!("./{}", path),
            CLIProvider::Gemini(_) => format!("@{}", path),
        }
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
        // Use relative path for @ referencing as gemini CLI handles it better
        let rel_agent_md = format!("forge/assets/agents/{}.md", self.persona_name);
        let agent_ref = provider.format_file_ref(&rel_agent_md);
        let protocol_ref = provider.format_file_ref("forge/protocol.md");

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

        context_content.push_str("\n## Semantic Intent (Reasoning Source)\n");
        context_content.push_str(&format!("{}\n", protocol_ref));

        // 1. Vision Path: forge/registry/vision.md
        let vision_path = self.project_root.join("forge/registry/vision.md");
        if vision_path.exists() {
            context_content.push_str(&format!(
                "{}\n",
                provider.format_file_ref("forge/registry/vision.md")
            ));
        }

        // 2. Facility Context Path: forge/FORGE.md
        let facility_context_path = self.project_root.join("forge/FORGE.md");
        if facility_context_path.exists() {
            context_content.push_str(&format!("{}\n", provider.format_file_ref("forge/FORGE.md")));
        }

        // 3. Manifest Path: forge/registry/manifest.json
        let manifest_path = self.project_root.join("forge/registry/manifest.json");
        if manifest_path.exists() {
            context_content.push_str(&format!(
                "{}\n",
                provider.format_file_ref("forge/registry/manifest.json")
            ));
        }

        // 4. Specification Path: forge/registry/specifications/<spec_id>/specification.md
        if let Some(spec_id) = self.specification_id {
            let spec_rel = format!("forge/registry/specifications/{}/specification.md", spec_id);
            let spec_path = self.project_root.join(&spec_rel);
            if spec_path.exists() {
                context_content.push_str(&format!("{}\n", provider.format_file_ref(&spec_rel)));
            }
        }

        // 5. Blueprint Path: forge/registry/specifications/<spec_id>/blueprints/<bp_id>/blueprint.md
        if let (Some(spec_id), Some(bp_id)) = (self.specification_id, self.blueprint_id) {
            let bp_rel = format!(
                "forge/registry/specifications/{}/blueprints/{}/blueprint.md",
                spec_id, bp_id
            );
            let bp_path = self.project_root.join(&bp_rel);
            if bp_path.exists() {
                context_content.push_str(&format!("{}\n", provider.format_file_ref(&bp_rel)));
            }
        }

        // 6. Task Path: forge/registry/specifications/<spec_id>/blueprints/<bp_id>/tasks/<t_id>.md
        if let (Some(spec_id), Some(bp_id), Some(t_id)) =
            (self.specification_id, self.blueprint_id, self.task_id)
        {
            let task_rel = format!(
                "forge/registry/specifications/{}/blueprints/{}/tasks/{}.md",
                spec_id, bp_id, t_id
            );
            let task_path = self.project_root.join(&task_rel);
            if task_path.exists() {
                context_content.push_str(&format!(
                    "\n## Technical Definition (Context Only)\n{}\n",
                    provider.format_file_ref(&task_rel)
                ));
            }
        }

        context_content.push_str("\n## Execution Mode\n");
        if self.is_interactive {
            context_content.push_str("INTERACTIVE: YES\n- You MUST engage the Director for approval via `ask_user`.\n- You SHALL NOT apply plans autonomously.\n");
        } else {
            context_content.push_str("INTERACTIVE: NO (Autonomous Recovery / Batch Mode)\n- You SHALL NOT use `ask_user`.\n- You MUST apply plans and state transitions autonomously.\n");
        }

        if let Some(extra) = self.extra_instruction {
            format!(
                "{} | ADDITIONAL INSTRUCTION: {} | NOTE: Use the furnace MCP server tools by their tool names (e.g., read_manifest, read_findings). DO NOT attempt to access them via file paths or .json files.\n\n{}",
                agent_ref, extra, context_content
            )
        } else {
            format!(
                "{} | NOTE: Use the furnace MCP server tools by their tool names (e.g., read_manifest, read_findings). DO NOT attempt to access them via file paths or .json files.\n\n{}",
                agent_ref, context_content
            )
        }
    }
}

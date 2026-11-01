use forge_core::init::assets::AGENTS;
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

    pub fn discover_from_root(root: &Path) -> Self {
        let local_agy = root.join("bin/agy");
        if local_agy.exists() {
            return CLIProvider {
                bin: local_agy.to_string_lossy().to_string(),
            };
        }
        Self::discover()
    }

    pub fn discover() -> Self {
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
        format!("[{name}](./{path})")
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
    pub pulse_timeout_seconds: Option<u64>,
    pub silence_timeout_seconds: Option<u64>,
    pub model: Option<&'a str>,
    pub effort: Option<&'a str>,
}

impl<'a> SpawnConfig<'a> {
    pub fn new(project_root: &'a Path, workspace_path: &'a Path, persona_name: &'a str) -> Self {
        Self {
            project_root,
            workspace_path,
            task_id: None,
            blueprint_id: None,
            specification_id: None,
            global_id: None,
            persona_name,
            is_interactive: false,
            extra_instruction: None,
            timeout_minutes: None,
            pulse_timeout_seconds: None,
            silence_timeout_seconds: None,
            model: None,
            effort: None,
        }
    }

    fn load_persona_directive(&self) -> Option<String> {
        let key = format!("{}.md", self.persona_name);
        let content = AGENTS
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, content)| *content)?;
        Some(format!("# SYSTEM ROLE DIRECTIVE\n{}\n\n", content.trim()))
    }

    fn load_facility_directive(&self) -> Option<String> {
        let content = forge_core::assets::EmbeddedAssetProvider::get_asset_from_path(
            "forge/assets/facility.md",
        )?;
        let text = String::from_utf8(content).ok()?;
        if text.trim().is_empty() {
            None
        } else {
            Some(format!(
                "# FORGE FACILITY MANDATES & PHILOSOPHY\n{}\n\n",
                text.trim()
            ))
        }
    }

    fn load_protocol_directive(&self) -> Option<String> {
        let content = forge_core::assets::EmbeddedAssetProvider::get_asset_from_path(
            "forge/assets/protocol.md",
        )?;
        let text = String::from_utf8(content).ok()?;
        if text.trim().is_empty() {
            None
        } else {
            Some(format!("# FORGE PRODUCTION PROTOCOL\n{}\n\n", text.trim()))
        }
    }

    pub fn build_prompt(&self, _provider: &CLIProvider) -> String {
        // Generate ephemeral context content for the prompt
        let mut context_content = String::new();

        if self.task_id.is_some() || self.blueprint_id.is_some() || self.specification_id.is_some()
        {
            context_content.push_str("# FORGE OPERATIONAL CONTEXT\n\n## Identifiers\n");
            if let Some(id) = self.task_id {
                context_content.push_str(&format!("task_id: {id}\n"));
            }
            if let Some(id) = self.blueprint_id {
                context_content.push_str(&format!("blueprint_id: {id}\n"));
            }
            if let Some(id) = self.specification_id {
                context_content.push_str(&format!("specification_id: {id}\n"));
            }
        }

        context_content.push_str("\n## Execution Mode\n");
        if self.is_interactive {
            context_content.push_str("INTERACTIVE: YES\n- You MUST engage the Director directly in conversation for approval.\n- Present your proposal or report to the Director in natural language text and await their feedback.\n- You SHALL NOT apply plans autonomously.\n");
        } else {
            context_content.push_str("INTERACTIVE: NO (Autonomous Recovery / Batch Mode)\n\
- You SHALL NOT use `ask_user`.\n\
- You MUST apply plans and state transitions autonomously.\n\
- Mandatory Synchronous Commands: When executing shell commands via `run_command`, you MUST ALWAYS explicitly specify `WaitMsBeforeAsync: 10000` (the maximum allowable limit). NEVER omit `WaitMsBeforeAsync` and NEVER rely on default command timeouts, so commands execute synchronously and avoid being demoted to background tasks.\n\
- Prohibition on Premature Turn Exit / Background Abandonment: You SHALL NOT output conversational prose stating that you are \"waiting for a background task\" (or \"waiting for compilation/test results\") and conclude your turn without tool calls! In non-interactive batch mode, yielding a turn without active tool calls causes your process to exit immediately and terminates running child tasks. If a command runs as a background task, you MUST actively poll it using `manage_task(Action=\"status\", TaskId=...)` until completion, or terminate it with `manage_task(Action=\"kill\", TaskId=...)` before concluding.\n\
- Background Task Cleanup (MANDATORY): If you launch any command that runs as a background task, you MUST wait for it to complete or explicitly terminate it with `manage_task(Action='kill', TaskId=...)` BEFORE transitioning the pulse phase or yielding. Leaving active background tasks running keeps your process alive and freezes the facility pipeline.\n\
- Terminal Action: Your final action MUST be your state transition tool call (`transition_pulse_phase` or `transition_task`). Once you transition the phase, DO NOT call any further tools (no file viewing, no shell commands, no timers). Yield your turn immediately with your final concise textual summary.\n");
        }

        let tools_content = match self.persona_name {
            "smith" => {
                "- `read_pulse`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_pulse\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\"})`\n\
- `read_task_definition`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_task_definition\", Arguments={\"specification_id\": \"<id>\", \"blueprint_id\": \"<id>\", \"task_id\": \"<id>\"})`\n\
- `read_gates`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_gates\", Arguments={})`\n\
- `patch_pulse`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"patch_pulse\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\", \"patch\": [{\"op\": \"replace\", \"path\": \"/context/...\", \"value\": ...}]})`\n\
- `append_finding`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"append_finding\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\", \"type\": \"VERDICT|CHECKPOINT|LESSON|STATE_CHANGE\", \"details\": \"...\", \"verdict\": \"PASS|FAIL|REWORK\"})`\n\
- `verify_purity`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"verify_purity\", Arguments={})`\n\
- `verify_modularity`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"verify_modularity\", Arguments={\"path\": \"<crates/.../file.rs>\"})` *(path relative to repository root)*\n\
- `transition_pulse_phase`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"transition_pulse_phase\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\", \"from_phase\": \"<FROM>\", \"to_phase\": \"<TO>\"})`\n"
            }
            "inspector" => {
                "- `read_pulse`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_pulse\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\"})`\n\
- `read_task_definition`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_task_definition\", Arguments={\"specification_id\": \"<id>\", \"blueprint_id\": \"<id>\", \"task_id\": \"<id>\"})`\n\
- `read_findings`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_findings\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\"})`\n\
- `read_gates`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_gates\", Arguments={})`\n\
- `patch_pulse`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"patch_pulse\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\", \"patch\": [{\"op\": \"replace\", \"path\": \"/context/...\", \"value\": ...}]})`\n\
- `append_finding`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"append_finding\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\", \"type\": \"VERDICT|CHECKPOINT|LESSON|STATE_CHANGE\", \"details\": \"...\", \"verdict\": \"PASS|FAIL|REWORK\"})`\n\
- `verify_ears`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"verify_ears\", Arguments={\"specification_id\": \"<id>\"})` *(or `{\"path\": \"<path>\"}` or `{\"text\": \"Ubiquitous: The system SHALL ...\"}`)*\n\
- `verify_bdd`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"verify_bdd\", Arguments={\"specification_id\": \"<id>\"})` *(or `{\"path\": \"<path>\"}` or `{\"text\": \"GIVEN ... WHEN ... THEN ...\"}`)*\n\
- `transition_pulse_phase`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"transition_pulse_phase\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\", \"from_phase\": \"<FROM>\", \"to_phase\": \"<TO>\"})`\n"
            }
            "auditor" => {
                "- `read_pulse`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_pulse\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\"})`\n\
- `read_task_definition`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_task_definition\", Arguments={\"specification_id\": \"<id>\", \"blueprint_id\": \"<id>\", \"task_id\": \"<id>\"})`\n\
- `read_findings`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_findings\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\"})`\n\
- `read_gates`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_gates\", Arguments={})`\n\
- `patch_pulse`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"patch_pulse\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\", \"patch\": [{\"op\": \"replace\", \"path\": \"/context/...\", \"value\": ...}]})`\n\
- `append_finding`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"append_finding\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\", \"type\": \"VERDICT|CHECKPOINT|LESSON|STATE_CHANGE\", \"details\": \"...\", \"verdict\": \"PASS|FAIL|REWORK\"})`\n\
- `verify_purity`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"verify_purity\", Arguments={})`\n\
- `verify_modularity`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"verify_modularity\", Arguments={\"path\": \"<crates/.../file.rs>\"})` *(path relative to repository root)*\n\
- `verify_coverage`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"verify_coverage\", Arguments={\"path\": \"<target/coverage/lcov.info>\"})` *(path relative to repository root)*\n\
- `transition_pulse_phase`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"transition_pulse_phase\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\", \"from_phase\": \"<FROM>\", \"to_phase\": \"<TO>\"})`\n"
            }
            "foreman" => {
                "- `read_pulse`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_pulse\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\"})`\n\
- `read_task_definition`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_task_definition\", Arguments={\"specification_id\": \"<id>\", \"blueprint_id\": \"<id>\", \"task_id\": \"<id>\"})`\n\
- `read_specification`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_specification\", Arguments={\"specification_id\": \"<id>\"})`\n\
- `read_manifest`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_manifest\", Arguments={})`\n\
- `read_findings`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_findings\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\"})`\n\
- `read_gates`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_gates\", Arguments={})`\n\
- `patch_pulse`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"patch_pulse\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\", \"patch\": [{\"op\": \"replace\", \"path\": \"/context/...\", \"value\": ...}]})`\n\
- `append_finding`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"append_finding\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\", \"type\": \"VERDICT|CHECKPOINT|LESSON|STATE_CHANGE\", \"details\": \"...\", \"verdict\": \"PASS|FAIL|REWORK\"})`\n\
- `transition_pulse_phase`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"transition_pulse_phase\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\", \"from_phase\": \"<FROM>\", \"to_phase\": \"<TO>\"})`\n\
- `transition_task`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"transition_task\", Arguments={\"specification_id\": \"<id>\", \"blueprint_id\": \"<id>\", \"task_id\": \"<id>\", \"from_status\": \"<READY|IN_PROGRESS>\", \"to_status\": \"<IN_PROGRESS|REVIEW>\"})`\n\
*(Note: Use for initialization (`READY -> IN_PROGRESS`, automatically sets phase to `IMPLEMENTATION`) or review handoff (`IN_PROGRESS -> REVIEW`, automatically sets phase to `REVIEW` and activates Chief).)*\n"
            }
            "integrator" => {
                "- `read_manifest`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_manifest\", Arguments={})`\n\
- `read_pulse`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_pulse\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\"})`\n\
- `read_findings`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_findings\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\"})`\n\
- `industrial_merge`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"industrial_merge\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\"})`\n\
- `append_finding`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"append_finding\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\", \"type\": \"LESSON\", \"details\": \"...\", \"verdict\": \"FAIL\"})`\n"
            }
            "chief" => {
                "- `read_pulse`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_pulse\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\"})`\n\
- `read_task_definition`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_task_definition\", Arguments={\"specification_id\": \"<id>\", \"blueprint_id\": \"<id>\", \"task_id\": \"<id>\"})`\n\
- `read_manifest`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_manifest\", Arguments={})`\n\
- `read_gates`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_gates\", Arguments={})`\n\
- `read_findings`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_findings\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\"})`\n\
- `read_audit_log`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_audit_log\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\"})`\n\
- `transition_task`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"transition_task\", Arguments={\"specification_id\": \"<id>\", \"blueprint_id\": \"<id>\", \"task_id\": \"<id>\", \"from_status\": \"REVIEW\", \"to_status\": \"PROPOSED\"})`\n\
*(Note: To approve review, call `transition_task` with `from_status=\"REVIEW\"` and `to_status=\"PROPOSED\"`. This automatically synchronizes the pulse phase to `PROPOSED`.)*\n"
            }
            "planner" => {
                "- `read_specification`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_specification\", Arguments={\"specification_id\": \"<id>\"})`\n\
- `read_manifest`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_manifest\", Arguments={})`\n\
- `read_gates`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_gates\", Arguments={})`\n\
- `read_blueprint`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_blueprint\", Arguments={\"specification_id\": \"<id>\", \"blueprint_id\": \"<id>\"})`\n\
- `write_blueprint`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"write_blueprint\", Arguments={\"specification_id\": \"<id>\", \"blueprint_id\": \"<id>\", \"content\": \"...\"})`\n\
- `read_task_definition`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_task_definition\", Arguments={\"specification_id\": \"<id>\", \"blueprint_id\": \"<id>\", \"task_id\": \"<id>\"})`\n\
- `write_task_definition`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"write_task_definition\", Arguments={\"specification_id\": \"<id>\", \"blueprint_id\": \"<id>\", \"task_id\": \"<id>\", \"content\": \"...\"})`\n\
- `patch_manifest`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"patch_manifest\", Arguments={\"patch\": [{\"op\": \"add\", \"path\": \"/specifications/...\", \"value\": ...}]})`\n\
- `verify_ears`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"verify_ears\", Arguments={\"specification_id\": \"<id>\", \"blueprint_id\": \"<id>\", \"task_id\": \"<id>\"})` *(or `{\"specification_id\": \"<id>\"}`)*\n\
- `verify_bdd`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"verify_bdd\", Arguments={\"specification_id\": \"<id>\", \"blueprint_id\": \"<id>\"})` *(or `{\"specification_id\": \"<id>\", \"blueprint_id\": \"<id>\", \"task_id\": \"<id>\"}`)*\n\
- `patch_pulse`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"patch_pulse\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\", \"patch\": [{\"op\": \"add\", \"path\": \"/context/extra/distillate\", \"value\": ...}]})`\n\
- `transition_task`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"transition_task\", Arguments={\"specification_id\": \"<id>\", \"blueprint_id\": \"<id>\", \"task_id\": \"<id>\", \"from_status\": \"<FROM>\", \"to_status\": \"READY\"})`\n\
- `transition_pulse_phase`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"transition_pulse_phase\", Arguments={\"specification_id\": \"<spec_id>\", \"blueprint_id\": \"<bp_id>\", \"task_id\": \"<task_id>\", \"from_phase\": \"<FROM>\", \"to_phase\": \"IDLE\"})`\n"
            }
            "analyst" => {
                "- `read_manifest`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_manifest\", Arguments={})`\n\
- `read_gates`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_gates\", Arguments={})`\n\
- `read_specification`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"read_specification\", Arguments={\"specification_id\": \"<id>\"})`\n\
- `write_specification`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"write_specification\", Arguments={\"specification_id\": \"<id>\", \"content\": \"...\"})`\n\
- `patch_manifest`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"patch_manifest\", Arguments={\"patch\": [{\"op\": \"add\", \"path\": \"/specifications/...\", \"value\": ...}]})`\n\
- `verify_ears`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"verify_ears\", Arguments={\"specification_id\": \"<id>\"})` *(or `{\"path\": \"forge/registry/vision.md\"}`)*\n\
- `verify_bdd`:\n  `call_mcp_tool(ServerName=\"furnace\", ToolName=\"verify_bdd\", Arguments={\"specification_id\": \"<id>\"})` *(or `{\"path\": \"forge/registry/vision.md\"}`)*\n"
            }
            _ => "",
        };

        if !tools_content.is_empty() {
            context_content.push_str("\n## Furnace MCP Tools (`call_mcp_tool`)\n\
All Furnace facility tools MUST be invoked using `call_mcp_tool` with `ServerName=\"furnace\"`.\n\
DO NOT run shell commands, cat schema files, or view `.json` files to discover schemas — use these exact parameters:\n");
            context_content.push_str(tools_content);
        }

        let body = if let Some(extra) = self.extra_instruction {
            format!("ADDITIONAL INSTRUCTION: {extra}\n\n{context_content}")
        } else {
            context_content
        };

        let mut prompt = String::new();

        if let Some(facility) = self.load_facility_directive() {
            prompt.push_str(&facility);
        }

        if let Some(protocol) = self.load_protocol_directive() {
            prompt.push_str(&protocol);
        }

        if let Some(persona) = self.load_persona_directive() {
            prompt.push_str(&persona);
        }

        prompt.push_str(&body);
        prompt
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod when_building_prompt {
        use super::*;
        use tempfile::tempdir;

        fn create_test_config(path: &Path) -> SpawnConfig<'_> {
            let mut config = SpawnConfig::new(path, path, "smith");
            config.task_id = Some("T01");
            config.global_id = Some("S0001-B001-T01");
            config.specification_id = Some("S0001");
            config.blueprint_id = Some("B001");
            config
        }

        #[test]
        fn should_build_correct_context_and_ephemeral_rules_for_known_persona() {
            let temp_dir = tempdir().unwrap();
            let project_path = temp_dir.path();
            let config = create_test_config(project_path); // persona_name: "smith"
            let provider = CLIProvider::new("agy".to_string());
            let prompt = config.build_prompt(&provider);

            assert!(prompt.contains("# FORGE FACILITY MANDATES & PHILOSOPHY"));
            assert!(prompt.contains("# FORGE PRODUCTION PROTOCOL"));
            assert!(prompt.contains("# FORGE OPERATIONAL CONTEXT"));
            assert!(prompt.contains("## Furnace MCP Tools (`call_mcp_tool`)"));
            assert!(prompt.contains("ServerName=\"furnace\""));
        }

        #[test]
        fn should_omit_global_id_completely_from_prompt_context_and_tool_templates_across_all_personas()
         {
            let temp_dir = tempdir().unwrap();
            let project_path = temp_dir.path();
            let provider = CLIProvider::new("agy".to_string());
            let personas = [
                "smith",
                "inspector",
                "auditor",
                "foreman",
                "integrator",
                "chief",
                "planner",
                "analyst",
            ];

            for persona in personas {
                let mut config = create_test_config(project_path);
                config.persona_name = persona;
                let prompt = config.build_prompt(&provider);

                let op_context = prompt
                    .split("# FORGE OPERATIONAL CONTEXT")
                    .nth(1)
                    .unwrap_or_else(|| {
                        panic!("prompt for {persona} should have operational context")
                    });

                assert!(
                    op_context.contains("task_id: T01"),
                    "Persona {persona} operational context should contain task_id: T01"
                );
                assert!(
                    op_context.contains("blueprint_id: B001"),
                    "Persona {persona} operational context should contain blueprint_id: B001"
                );
                assert!(
                    op_context.contains("specification_id: S0001"),
                    "Persona {persona} operational context should contain specification_id: S0001"
                );
                assert!(
                    !op_context.contains("global_id"),
                    "Operational context and tool templates for {persona} should contain zero occurrences of global_id, but got: {op_context}"
                );
            }
        }

        #[test]
        fn should_omit_tools_section_for_unrecognized_persona() {
            let temp_dir = tempdir().unwrap();
            let project_path = temp_dir.path();
            let mut config = create_test_config(project_path);
            config.persona_name = "unrecognized-persona";
            let provider = CLIProvider::new("agy".to_string());
            let prompt = config.build_prompt(&provider);

            assert!(prompt.contains("# FORGE FACILITY MANDATES & PHILOSOPHY"));
            assert!(prompt.contains("# FORGE PRODUCTION PROTOCOL"));
            assert!(prompt.contains("# FORGE OPERATIONAL CONTEXT"));
            assert!(!prompt.contains("## Furnace MCP Tools"));
        }

        #[test]
        fn should_provide_exact_authorized_tools_for_planner() {
            let temp_dir = tempdir().unwrap();
            let project_path = temp_dir.path();
            let mut config = create_test_config(project_path);
            config.persona_name = "planner";
            let provider = CLIProvider::new("agy".to_string());
            let prompt = config.build_prompt(&provider);

            assert!(prompt.contains("ToolName=\"write_task_definition\""));
            assert!(prompt.contains("ToolName=\"write_blueprint\""));
            assert!(prompt.contains("ToolName=\"patch_manifest\""));
            assert!(prompt.contains("ToolName=\"read_specification\""));
            assert!(!prompt.contains("ToolName=\"industrial_merge\""));
            assert!(!prompt.contains("ToolName=\"write_specification\""));
        }

        #[test]
        fn should_provide_exact_authorized_tools_for_analyst() {
            let temp_dir = tempdir().unwrap();
            let project_path = temp_dir.path();
            let mut config = create_test_config(project_path);
            config.persona_name = "analyst";
            let provider = CLIProvider::new("agy".to_string());
            let prompt = config.build_prompt(&provider);

            assert!(prompt.contains("ToolName=\"write_specification\""));
            assert!(prompt.contains("ToolName=\"patch_manifest\""));
            assert!(!prompt.contains("ToolName=\"industrial_merge\""));
            assert!(!prompt.contains("ToolName=\"write_blueprint\""));
            assert!(!prompt.contains("ToolName=\"transition_task\""));
        }

        #[test]
        fn should_provide_exact_authorized_tools_for_integrator() {
            let temp_dir = tempdir().unwrap();
            let project_path = temp_dir.path();
            let mut config = create_test_config(project_path);
            config.persona_name = "integrator";
            let provider = CLIProvider::new("agy".to_string());
            let prompt = config.build_prompt(&provider);

            assert!(prompt.contains("ToolName=\"industrial_merge\""));
            assert!(prompt.contains("ToolName=\"read_manifest\""));
            assert!(prompt.contains("ToolName=\"read_findings\""));
            assert!(!prompt.contains("ToolName=\"transition_pulse_phase\""));
            assert!(!prompt.contains("ToolName=\"write_specification\""));
        }

        #[test]
        fn should_include_extra_instructions_when_present() {
            let temp_dir = tempdir().unwrap();
            let project_path = temp_dir.path();
            let mut config = create_test_config(project_path);
            config.persona_name = "unrecognized-persona";
            config.extra_instruction = Some("Verify dependency versions");
            let provider = CLIProvider::new("agy".to_string());
            let prompt = config.build_prompt(&provider);

            assert!(prompt.contains("ADDITIONAL INSTRUCTION: Verify dependency versions"));
            assert!(prompt.contains("# FORGE OPERATIONAL CONTEXT"));
        }

        #[test]
        fn should_prepend_facility_protocol_and_persona_directives_for_known_persona() {
            let temp_dir = tempdir().unwrap();
            let project_path = temp_dir.path();
            let config = create_test_config(project_path); // persona_name: "smith"
            let provider = CLIProvider::new("agy".to_string());
            let prompt = config.build_prompt(&provider);

            assert!(prompt.contains("# FORGE FACILITY MANDATES & PHILOSOPHY"));
            assert!(prompt.contains("# FORGE PRODUCTION PROTOCOL"));
            assert!(prompt.contains("# SYSTEM ROLE DIRECTIVE"));
            assert!(prompt.contains("ROLE: SMITH (Builder)"));
            assert!(prompt.contains("# FORGE OPERATIONAL CONTEXT"));
        }

        #[test]
        fn should_omit_persona_directive_for_unknown_persona() {
            let temp_dir = tempdir().unwrap();
            let project_path = temp_dir.path();
            let mut config = create_test_config(project_path);
            config.persona_name = "unrecognized-persona";
            let provider = CLIProvider::new("agy".to_string());
            let prompt = config.build_prompt(&provider);

            assert!(prompt.contains("# FORGE FACILITY MANDATES & PHILOSOPHY"));
            assert!(prompt.contains("# FORGE PRODUCTION PROTOCOL"));
            assert!(!prompt.contains("# SYSTEM ROLE DIRECTIVE"));
        }

        #[test]
        fn should_enforce_synchronous_commands_and_no_abandonment_in_batch_mode() {
            let temp_dir = tempdir().unwrap();
            let project_path = temp_dir.path();
            let mut config = create_test_config(project_path);
            config.is_interactive = false;
            let provider = CLIProvider::new("agy".to_string());
            let prompt = config.build_prompt(&provider);

            assert!(prompt.contains("Mandatory Synchronous Commands"));
            assert!(prompt.contains("WaitMsBeforeAsync: 10000"));
            assert!(prompt.contains("Prohibition on Premature Turn Exit / Background Abandonment"));
            assert!(prompt.contains("Background Task Cleanup (MANDATORY)"));
        }
    }
}

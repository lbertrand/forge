use crate::commands::work::worker::executor::{CLIProvider, SpawnConfig};
use std::path::Path;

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

mod when_formatting_file_references {
    use super::*;

    #[test]
    fn should_use_relative_paths_for_antigravity_provider() {
        let provider = CLIProvider::new("agy".to_string());
        assert_eq!(
            provider.format_file_ref("forge/protocol.md"),
            "[protocol.md](./forge/protocol.md)"
        );
    }
}

mod when_building_prompt {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn should_inject_relative_file_references_for_persona_only() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        let config = create_test_config(project_path);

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
}

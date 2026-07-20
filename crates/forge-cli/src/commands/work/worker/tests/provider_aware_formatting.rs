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
    fn should_build_correct_context_and_ephemeral_rules() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        let config = create_test_config(project_path);
        let provider = CLIProvider::new("agy".to_string());
        let prompt = config.build_prompt(&provider);

        // Verify structure matches expected context content exactly
        let expected = "# FORGE OPERATIONAL CONTEXT\n\n## Identifiers\ntask_id: T01\nblueprint_id: B001\nspecification_id: S0001\nglobal_id: S0001-B001-T01\n\n## Execution Mode\nINTERACTIVE: NO (Autonomous Recovery / Batch Mode)\n- You SHALL NOT use `ask_user`.\n- You MUST apply plans and state transitions autonomously.\n- You MUST NOT yield or end your turn to wait for background tasks. If you launch a background task (e.g., cargo test or quality gates), you MUST poll its status using `manage_task` with action `status` in a loop until it is COMPLETED before proceeding to final transition or yield.\n";
        assert_eq!(prompt, expected);
    }

    #[test]
    fn should_include_extra_instructions_when_present() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        let mut config = create_test_config(project_path);
        config.extra_instruction = Some("Verify dependency versions");
        let provider = CLIProvider::new("agy".to_string());
        let prompt = config.build_prompt(&provider);

        assert!(prompt.starts_with("ADDITIONAL INSTRUCTION: Verify dependency versions\n\n"));
        assert!(prompt.contains("# FORGE OPERATIONAL CONTEXT"));
    }
}

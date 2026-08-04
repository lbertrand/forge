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
        let mut config = create_test_config(project_path);
        // No matching AGENTS entry, so this isolates the context/execution-mode
        // assertion from the persona directive tested separately below.
        config.persona_name = "unrecognized-persona";
        let provider = CLIProvider::new("agy".to_string());
        let prompt = config.build_prompt(&provider);

        // Verify structure matches expected context content exactly
        let expected = "# FORGE OPERATIONAL CONTEXT\n\n## Identifiers\ntask_id: T01\nblueprint_id: B001\nspecification_id: S0001\nglobal_id: S0001-B001-T01\n\n## Execution Mode\nINTERACTIVE: NO (Autonomous Recovery / Batch Mode)\n- You SHALL NOT use `ask_user`.\n- You MUST apply plans and state transitions autonomously.\n- When running long-running background shell commands (e.g., cargo test), you MUST poll their completion via `manage_task` before evaluating findings. However, once your role's specific task transition or baton pass is complete, you MUST yield and terminate execution immediately.\n";
        assert_eq!(prompt, expected);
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

        assert!(prompt.starts_with("ADDITIONAL INSTRUCTION: Verify dependency versions\n\n"));
        assert!(prompt.contains("# FORGE OPERATIONAL CONTEXT"));
    }

    #[test]
    fn should_prepend_persona_directive_for_known_persona() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        let config = create_test_config(project_path); // persona_name: "smith"
        let provider = CLIProvider::new("agy".to_string());
        let prompt = config.build_prompt(&provider);

        assert!(prompt.starts_with("# SYSTEM ROLE DIRECTIVE\n"));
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

        assert!(!prompt.contains("# SYSTEM ROLE DIRECTIVE"));
    }
}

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
        model: None,
        effort: None,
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
        config.persona_name = "unrecognized-persona";
        let provider = CLIProvider::new("agy".to_string());
        let prompt = config.build_prompt(&provider);

        assert!(prompt.contains("# FORGE FACILITY MANDATES & PHILOSOPHY"));
        assert!(prompt.contains("# FORGE PRODUCTION PROTOCOL"));
        assert!(prompt.contains("# FORGE OPERATIONAL CONTEXT"));
        assert!(prompt.contains("task_id: T01"));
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
}

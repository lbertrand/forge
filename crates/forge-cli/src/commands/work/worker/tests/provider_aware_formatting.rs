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
            "./forge/protocol.md"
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

        // Antigravity provider
        let antigravity_provider = CLIProvider::new("agy".to_string());
        let antigravity_prompt = config.build_prompt(&antigravity_provider);
        assert!(antigravity_prompt.contains("./forge/assets/agents/smith.md"));
        assert!(!antigravity_prompt.contains("@forge/assets/agents/smith.md"));
        assert!(!antigravity_prompt.contains("forge/registry/vision.md"));
        assert!(!antigravity_prompt.contains("forge/protocol.md"));
        assert!(!antigravity_prompt.contains("forge/assets/protocol.md"));
    }
}

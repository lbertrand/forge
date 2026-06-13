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
    fn should_use_gemini_syntax_for_gemini_provider() {
        let provider = CLIProvider::Gemini("gemini".to_string());
        assert_eq!(
            provider.format_file_ref("forge/protocol.md"),
            "@forge/protocol.md"
        );
    }

    #[test]
    fn should_use_relative_paths_for_antigravity_provider() {
        let provider = CLIProvider::Antigravity("agy".to_string());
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
    fn should_inject_provider_aware_file_references() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        let config = create_test_config(project_path);

        // Create vision file in temp dir
        let vision_file = project_path.join("forge/registry/vision.md");
        std::fs::create_dir_all(vision_file.parent().unwrap()).unwrap();
        std::fs::write(&vision_file, "vision info").unwrap();

        // Gemini provider
        let gemini_provider = CLIProvider::Gemini("gemini".to_string());
        let gemini_prompt = config.build_prompt(&gemini_provider);
        assert!(gemini_prompt.contains("@forge/registry/vision.md"));
        assert!(gemini_prompt.contains("@forge/assets/agents/smith.md"));

        // Antigravity provider
        let antigravity_provider = CLIProvider::Antigravity("agy".to_string());
        let antigravity_prompt = config.build_prompt(&antigravity_provider);
        assert!(antigravity_prompt.contains("./forge/registry/vision.md"));
        assert!(!antigravity_prompt.contains("@forge/registry/vision.md"));
        assert!(antigravity_prompt.contains("./forge/assets/agents/smith.md"));
        assert!(!antigravity_prompt.contains("@forge/assets/agents/smith.md"));
    }

    #[test]
    fn should_inject_explicit_protocol_reference() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        let config = create_test_config(project_path);

        let antigravity_provider = CLIProvider::Antigravity("agy".to_string());
        let prompt = config.build_prompt(&antigravity_provider);

        // Ensure forge/protocol.md is explicitly injected
        assert!(prompt.contains("./forge/protocol.md"));
    }
}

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

#[test]
fn test_gemini_formatting() {
    let provider = CLIProvider::Gemini("gemini".to_string());
    assert_eq!(
        provider.format_file_ref("forge/protocol.md"),
        "@forge/protocol.md"
    );
}

#[test]
fn test_antigravity_formatting() {
    let provider = CLIProvider::Antigravity("agy".to_string());
    assert_eq!(
        provider.format_file_ref("forge/protocol.md"),
        "./forge/protocol.md"
    );
}

#[test]
fn test_build_prompt_with_provider_aware_formatting() {
    use tempfile::tempdir;
    let temp = tempdir().unwrap();
    let path = temp.path();
    let config = create_test_config(path);

    // Create vision file in temp dir
    let vision_file = path.join("forge/registry/vision.md");
    std::fs::create_dir_all(vision_file.parent().unwrap()).unwrap();
    std::fs::write(&vision_file, "vision info").unwrap();

    // Gemini provider
    let gemini = CLIProvider::Gemini("gemini".to_string());
    let prompt_gemini = config.build_prompt(&gemini);
    assert!(prompt_gemini.contains("@forge/registry/vision.md"));
    assert!(prompt_gemini.contains("@forge/assets/agents/smith.md"));

    // Antigravity provider
    let agy = CLIProvider::Antigravity("agy".to_string());
    let prompt_agy = config.build_prompt(&agy);
    assert!(prompt_agy.contains("./forge/registry/vision.md"));
    assert!(!prompt_agy.contains("@forge/registry/vision.md"));
    assert!(prompt_agy.contains("./forge/assets/agents/smith.md"));
    assert!(!prompt_agy.contains("@forge/assets/agents/smith.md"));
}

#[test]
fn test_explicit_protocol_injection() {
    use tempfile::tempdir;
    let temp = tempdir().unwrap();
    let path = temp.path();
    let config = create_test_config(path);

    let agy = CLIProvider::Antigravity("agy".to_string());
    let prompt = config.build_prompt(&agy);

    // Ensure forge/protocol.md is explicitly injected
    assert!(prompt.contains("./forge/protocol.md"));
}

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
        task_path: None,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
        facility_context_path: None,
        manifest_path: None,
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
        "forge/protocol.md"
    );
}

#[test]
fn test_build_prompt_with_provider_aware_formatting() {
    let path = Path::new("/root");
    let mut config = create_test_config(path);
    config.vision_path = Some(Path::new("/root/forge/registry/vision.md"));

    // Gemini provider
    let gemini = CLIProvider::Gemini("gemini".to_string());
    let prompt_gemini = config.build_prompt(&gemini);
    assert!(prompt_gemini.contains("@forge/registry/vision.md"));
    assert!(prompt_gemini.contains("@forge/assets/agents/smith.md"));

    // Antigravity provider
    let agy = CLIProvider::Antigravity("agy".to_string());
    let prompt_agy = config.build_prompt(&agy);
    assert!(prompt_agy.contains("forge/registry/vision.md"));
    assert!(!prompt_agy.contains("@forge/registry/vision.md"));
    assert!(prompt_agy.contains("forge/assets/agents/smith.md"));
    assert!(!prompt_agy.contains("@forge/assets/agents/smith.md"));
}

#[test]
fn test_explicit_protocol_injection() {
    let path = Path::new("/root");
    let config = create_test_config(path);

    let agy = CLIProvider::Antigravity("agy".to_string());
    let prompt = config.build_prompt(&agy);

    // Ensure forge/protocol.md is explicitly injected
    assert!(prompt.contains("forge/protocol.md"));
}

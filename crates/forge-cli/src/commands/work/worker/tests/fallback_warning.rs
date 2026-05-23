use crate::commands::work::worker::executor::{AgentExecutor, RealExecutor, SpawnConfig};
use crate::commands::work::worker::tests::setup_mock_gemini;
use forge_core::test_utils::SERIAL_TEST;
use std::path::Path;
use tempfile::tempdir;

fn create_test_config(path: &Path) -> SpawnConfig<'_> {
    SpawnConfig {
        project_root: path,
        workspace_path: path,
        task_id: Some("T02"),
        global_id: Some("S0017-B001-T02"),
        specification_id: Some("S0017"),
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

#[tokio::test]
async fn test_gemini_fallback_warning_visibility() {
    let _guard = SERIAL_TEST.lock().await.unwrap();

    let dir = tempdir().unwrap();
    let path = dir.path();
    setup_mock_gemini(path, 0);

    // Ensure agy is NOT in environment to force fallback to gemini
    unsafe {
        std::env::remove_var("FORGE_AGY_BINARY");
        // We also need to make sure 'agy' is not in PATH, but setup_mock_gemini
        // usually sets FORGE_GEMINI_BINARY.
        // CLIProvider::discover priorities:
        // 1. FORGE_AGY_BINARY
        // 2. agy in PATH
        // 3. FORGE_GEMINI_BINARY
        // 4. gemini fallback

        // If we want to hit Gemini(bin) from FORGE_GEMINI_BINARY, we just need to
        // make sure #1 and #2 are missing.
        let old_path = std::env::var("PATH").ok();
        std::env::set_var("PATH", ""); // Clear PATH to avoid finding 'agy'

        let executor = RealExecutor;
        let config = create_test_config(path);

        // We can't easily capture println! in unit tests, but we can at least
        // ensure it runs without panicking and we can see it with --nocapture.
        let _ = executor
            .start(config)
            .await
            .expect("Failed to start executor");

        if let Some(p) = old_path {
            std::env::set_var("PATH", p);
        }
    }
}

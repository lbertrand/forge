use crate::commands::work::worker::{MockExecutor, SpawnConfig, spawn_agent};
use std::time::Duration;
use tempfile::tempdir;

fn create_interactive_config<'a>(path: &'a std::path::Path) -> SpawnConfig<'a> {
    SpawnConfig {
        project_root: path,
        workspace_path: path,
        task_id: Some("T01"),
        global_id: Some("S0016-B001-T01"),
        specification_id: Some("S0016"),
        blueprint_id: Some("B001"),
        persona_name: "analyst",
        is_interactive: true,
        extra_instruction: None,
        timeout_minutes: Some(1), // Short timeout
        task_path: None,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
        facility_context_path: None,
        manifest_path: None,
    }
}

#[tokio::test]
async fn test_spawn_agent_interactive_bypasses_timeout() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let config = create_interactive_config(path);

    // Mock that takes 2 seconds, which is longer than the 1-second silence timeout we'll set
    let executor = MockExecutor::new(true).with_delay(Duration::from_secs(2));

    unsafe {
        std::env::set_var("FORGE_SILENCE_TIMEOUT_SECONDS", "1");
    }

    let (_tx, rx) = tokio::sync::watch::channel(false);
    let res = spawn_agent(&executor, config, rx).await;

    // Should succeed because timeout is bypassed
    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_SILENCE_TIMEOUT_SECONDS");
    }
}

#[tokio::test]
async fn test_spawn_agent_interactive_failure() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let config = create_interactive_config(path);

    let executor = MockExecutor::new(false); // Should return exit status 1

    let (_tx, rx) = tokio::sync::watch::channel(false);
    let res = spawn_agent(&executor, config, rx).await;

    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("interactive session exited with status")
    );
}

use crate::commands::work::worker::executor::{AgentExecutor, RealExecutor, SpawnConfig};
use forge_core::test_utils::SERIAL_TEST;
use std::path::Path;
use tempfile::tempdir;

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

#[tokio::test]
async fn test_real_executor_args_gemini() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path();

    // Force Gemini
    unsafe {
        std::env::set_var("FORGE_FORCE_CLI", "gemini");
        std::env::set_var("FORGE_GEMINI_BINARY", "gemini-test");
    }

    let executor = RealExecutor;
    let config = create_test_config(path);
    let args = executor.args(&config);

    assert!(args.contains(&"--skip-trust".to_string()));
    assert!(args.contains(&"-p".to_string()));
    assert!(args.contains(&"-y".to_string()));
    assert!(!args.contains(&"--log-file".to_string()));

    unsafe {
        std::env::remove_var("FORGE_FORCE_CLI");
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_real_executor_args_antigravity() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path();

    // Force Antigravity
    unsafe {
        std::env::set_var("FORGE_FORCE_CLI", "agy");
        std::env::set_var("FORGE_AGY_BINARY", "agy-test");
    }

    let executor = RealExecutor;
    let config = create_test_config(path);
    let args = executor.args(&config);

    assert!(args.contains(&"--log-file".to_string()));
    assert!(args.contains(&"/dev/stderr".to_string()));
    assert!(args.contains(&"--add-dir".to_string()));
    assert!(args.contains(&config.workspace_path.to_str().unwrap().to_string()));
    assert!(args.contains(&"--dangerously-skip-permissions".to_string()));
    assert!(args.contains(&"--print-timeout".to_string()));
    assert!(args.contains(&"60m".to_string()));
    assert!(args.contains(&"--print".to_string()));
    assert!(!args.contains(&"--skip-trust".to_string()));

    unsafe {
        std::env::remove_var("FORGE_FORCE_CLI");
        std::env::remove_var("FORGE_AGY_BINARY");
    }
}

#[tokio::test]
async fn test_real_executor_args_interactive_agy() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path();

    // Force Antigravity
    unsafe {
        std::env::set_var("FORGE_FORCE_CLI", "agy");
        std::env::set_var("FORGE_AGY_BINARY", "agy-test");
    }

    let executor = RealExecutor;
    let mut config = create_test_config(path);
    config.is_interactive = true;
    let args = executor.args(&config);

    assert!(args.contains(&"--log-file".to_string()));
    assert!(args.contains(&"--add-dir".to_string()));
    assert!(args.contains(&config.workspace_path.to_str().unwrap().to_string()));
    assert!(args.contains(&"--prompt-interactive".to_string()));
    assert!(!args.contains(&"--dangerously-skip-permissions".to_string()));
    assert!(!args.contains(&"--print".to_string()));

    unsafe {
        std::env::remove_var("FORGE_FORCE_CLI");
        std::env::remove_var("FORGE_AGY_BINARY");
    }
}

#[tokio::test]
async fn test_real_executor_args_with_model() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path();

    unsafe {
        std::env::set_var("FORGE_MODEL", "my-custom-model");
        std::env::set_var("FORGE_FORCE_CLI", "gemini");
    }

    let executor = RealExecutor;
    let config = create_test_config(path);
    let args = executor.args(&config);

    assert!(args.contains(&"-m".to_string()));
    assert!(args.contains(&"my-custom-model".to_string()));

    unsafe {
        std::env::remove_var("FORGE_MODEL");
        std::env::remove_var("FORGE_FORCE_CLI");
    }
}

#[tokio::test]
async fn test_real_executor_args_antigravity_with_timeout_minutes() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path();

    unsafe {
        std::env::set_var("FORGE_FORCE_CLI", "agy");
        std::env::set_var("FORGE_AGY_BINARY", "agy-test");
    }

    let executor = RealExecutor;
    let mut config = create_test_config(path);
    config.timeout_minutes = Some(15);
    let args = executor.args(&config);

    assert!(args.contains(&"--print-timeout".to_string()));
    assert!(args.contains(&"15m".to_string()));

    unsafe {
        std::env::remove_var("FORGE_FORCE_CLI");
        std::env::remove_var("FORGE_AGY_BINARY");
    }
}

#[tokio::test]
async fn test_real_executor_args_antigravity_with_print_timeout_env() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path();

    unsafe {
        std::env::set_var("FORGE_FORCE_CLI", "agy");
        std::env::set_var("FORGE_AGY_BINARY", "agy-test");
        std::env::set_var("FORGE_PRINT_TIMEOUT", "45m");
    }

    let executor = RealExecutor;
    let mut config = create_test_config(path);
    config.timeout_minutes = Some(15); // Env variable should override this
    let args = executor.args(&config);

    assert!(args.contains(&"--print-timeout".to_string()));
    assert!(args.contains(&"45m".to_string()));
    assert!(!args.contains(&"15m".to_string()));

    unsafe {
        std::env::remove_var("FORGE_FORCE_CLI");
        std::env::remove_var("FORGE_AGY_BINARY");
        std::env::remove_var("FORGE_PRINT_TIMEOUT");
    }
}

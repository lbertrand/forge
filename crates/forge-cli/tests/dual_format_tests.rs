use forge_cli::commands::work::orchestrator::run_with_writer;
use forge_core::pure::task_machine::{TaskStatus, BlueprintStatus};
use forge_core::registry;
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::process::Command;
use tempfile::tempdir;

#[tokio::test]
async fn test_governor_handles_toon_tasks() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path();

    // Setup git
    Command::new("git").arg("init").current_dir(path).output().unwrap();
    Command::new("git").args(["config", "user.email", "t@e.com"]).current_dir(path).output().unwrap();
    Command::new("git").args(["config", "user.name", "t"]).current_dir(path).output().unwrap();
    fs::write(path.join("a"), "a").unwrap();
    Command::new("git").arg("add").arg(".").current_dir(path).output().unwrap();
    Command::new("git").args(["commit", "-m", "i"]).current_dir(path).output().unwrap();

    // Setup hierarchy
    let reg_dir = path.join("forge/registry");
    let tasks_dir = reg_dir.join("specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&tasks_dir).unwrap();

    let manifest = registry::Manifest {
        specifications: vec![
            registry::SpecificationEntry {
                id: "S0001".to_string(),
                blueprints: vec![
                    registry::BlueprintEntry { id: "B001".to_string(), status: Some(BlueprintStatus::Approved), ..Default::default() }
                ],
                ..Default::default()
            }
        ],
        ..Default::default()
    };
    registry::write_manifest(&reg_dir.join("manifest.json"), &manifest).unwrap();

    // Create TOON task
    let task = registry::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    let toon_content = toon_format::encode_default(&task).unwrap();
    fs::write(tasks_dir.join("T01.toon"), toon_content).unwrap();

    // Mock gemini
    fs::create_dir_all(path.join("forge/.runtime")).unwrap();
    fs::write(path.join("forge/.runtime/furnace.lock"), "1234").unwrap();
    let mock_gemini = path.join("mock.sh");
    fs::write(&mock_gemini, "#!/bin/sh\necho \"pulse COMPLETED\"\nexit 0").unwrap();
    Command::new("chmod").arg("+x").arg(&mock_gemini).status().unwrap();
    unsafe { std::env::set_var("FORGE_GEMINI_BINARY", &mock_gemini); }

    let mut buffer = Vec::new();
    let _ = run_with_writer(path.to_path_buf(), false, false, 1, 50, &mut buffer).await;

    // Verify TOON task was updated (read it back)
    let updated = registry::read_task(&tasks_dir.join("T01.toon")).unwrap();
    assert_eq!(updated.status, TaskStatus::Completed);

    unsafe { std::env::remove_var("FORGE_GEMINI_BINARY"); }
}

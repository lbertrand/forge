use forge_cli::commands::work::orchestrator::run_with_writer;
use forge_core::pure::task_machine::{BlueprintStatus, TaskStatus};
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
    Command::new("git")
        .arg("init")
        .current_dir(path)
        .output()
        .unwrap();
    Command::new("git")
        .args(["config", "user.email", "t@e.com"])
        .current_dir(path)
        .output()
        .unwrap();
    Command::new("git")
        .args(["config", "user.name", "t"])
        .current_dir(path)
        .output()
        .unwrap();
    fs::write(path.join("a"), "a").unwrap();
    Command::new("git")
        .arg("add")
        .arg(".")
        .current_dir(path)
        .output()
        .unwrap();
    Command::new("git")
        .args(["commit", "-m", "i"])
        .current_dir(path)
        .output()
        .unwrap();

    // Setup hierarchy
    let reg_dir = path.join("forge/registry");
    let tasks_dir = reg_dir.join("specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&tasks_dir).unwrap();

    let manifest = registry::Manifest {
        specifications: vec![registry::SpecificationEntry {
            id: "S0001".to_string(),
            blueprints: vec![registry::BlueprintEntry {
                id: "B001".to_string(),
                status: Some(BlueprintStatus::Approved),
                ..Default::default()
            }],
            ..Default::default()
        }],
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

    Command::new("git")
        .arg("add")
        .arg(".")
        .current_dir(path)
        .output()
        .unwrap();
    Command::new("git")
        .args(["commit", "-m", "add task"])
        .current_dir(path)
        .output()
        .unwrap();

    // Mock gemini
    fs::create_dir_all(path.join("forge/.runtime")).unwrap();
    fs::write(path.join("forge/.runtime/furnace.lock"), "1234").unwrap();
    let mock_gemini = path.join("mock.sh");
    let script = format!(
        r#"#!/bin/sh
echo "activity"
mkdir -p "{0}/forge/.runtime/pulses"
printf '{{"context":{{"assigned_role":"FOREMAN","current_phase":"COMPLETED","failure_count":0,"completed_steps":[],"planned_steps":[]}},"findings":[],"memory":[],"checkpoints":[]}}' > "{0}/forge/.runtime/pulses/S0001-B001-T01.json"
sed -i.bak 's/status: READY/status: VERIFIED/' "{0}/forge/.runtime/workspaces/S0001-B001-T01/forge/registry/specifications/S0001/blueprints/B001/tasks/T01.toon"
echo "pulse COMPLETED"
exit 0"#,
        path.display()
    );
    fs::write(&mock_gemini, script).unwrap();
    let mut perms = fs::metadata(&mock_gemini).unwrap().permissions();
    use std::os::unix::fs::PermissionsExt;
    perms.set_mode(0o755);
    fs::set_permissions(&mock_gemini, perms).unwrap();
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &mock_gemini);
    }

    let mut buffer = Vec::new();
    if let Err(e) = run_with_writer(path.to_path_buf(), false, false, 1, 50, &mut buffer).await {
        println!("Error: {}", e);
    }
    println!("{}", String::from_utf8_lossy(&buffer));

    // Verify TOON task was updated (read it back)
    let updated = registry::read_task(&tasks_dir.join("T01.toon")).unwrap();
    println!("Updated status: {}", updated.status);
    assert_eq!(updated.status, TaskStatus::Verified);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

use forge_cli::commands::merge;
use forge_core::industrial::merge::IndustrialMergeService;
use forge_core::registry::{self, Task, TaskStatus};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::tempdir;

fn setup_git_repo(path: &Path) {
    Command::new("git")
        .arg("-C")
        .arg(path)
        .arg("init")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["config", "user.email", "test@example.com"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["config", "user.name", "Test"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["config", "commit.gpgsign", "false"])
        .output()
        .unwrap();

    // Initial commit to establish main
    fs::write(path.join("README.md"), "# Initial").unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .arg("add")
        .arg(".")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["commit", "-m", "Initial commit"])
        .output()
        .unwrap();
}

fn setup_forge_env(root: &Path) {
    let reg_dir = root.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    let manifest = r#"{
        "project": "Test",
        "version": "1.0.0",
        "specifications": [
            {
                "id": "S0001",
                "title": "Spec 1",
                "file": "S0001.md",
                "blueprints": [
                    {
                        "id": "B001",
                        "title": "BP 1",
                        "tasks": [
                            {
                                "id": "T01",
                                "title": "Task 1",
                                "status": "APPROVED"
                            }
                        ]
                    }
                ]
            }
        ]
    }"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    let spec_dir = reg_dir.join("specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&spec_dir).unwrap();

    let task = Task {
        id: "T01".to_string(),
        title: "Task 1".to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    fs::write(spec_dir.join("T01.md"), task.to_markdown()).unwrap();

    // Create a branch for the task
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["checkout", "-b", "task/S0001-B001-T01"])
        .output()
        .unwrap();
    fs::write(root.join("T01.txt"), "Task 1 content").unwrap();
    Command::new("git")
        .arg("-C")
        .arg(root)
        .arg("add")
        .arg(".")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["commit", "-m", "feat(S0001-B001-T01): Task 1"])
        .output()
        .unwrap();

    // Switch back to master
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["checkout", "master"])
        .output()
        .unwrap();

    // Setup runtime pulse
    let pulse_dir = root.join("forge/_runtime/tasks/S0001-B001-T01");
    fs::create_dir_all(&pulse_dir).unwrap();
    fs::write(
        pulse_dir.join("pulse.json"),
        r#"{"context": {"status": "APPROVED"}}"#,
    )
    .unwrap();
    fs::write(pulse_dir.join("findings.log"), "Test finding").unwrap();
}

#[tokio::test]
async fn test_merge_parity_cli_vs_agent() {
    let _guard = SERIAL_TEST.lock().await.unwrap();

    let temp_cli = tempdir().unwrap();
    let root_cli = temp_cli.path();
    setup_git_repo(root_cli);
    setup_forge_env(root_cli);

    let temp_agent = tempdir().unwrap();
    let root_agent = temp_agent.path();
    setup_git_repo(root_agent);
    setup_forge_env(root_agent);

    // Path 1: CLI
    merge::run(root_cli.to_path_buf()).unwrap();

    // Path 2: Agent (Service direct call)
    let service = IndustrialMergeService::new(root_agent.to_path_buf());
    service.perform_industrial_merge("S0001-B001-T01").unwrap();

    // Verify Parity

    // 1. Filesystem parity in main branch
    let files_cli: Vec<_> = fs::read_dir(root_cli)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    let files_agent: Vec<_> = fs::read_dir(root_agent)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(files_cli, files_agent);

    let t1_content_cli = fs::read_to_string(root_cli.join("T01.txt")).unwrap();
    let t1_content_agent = fs::read_to_string(root_agent.join("T01.txt")).unwrap();
    assert_eq!(t1_content_cli, t1_content_agent);

    // 2. Registry status parity
    let _manifest_cli =
        registry::read_manifest(&root_cli.join("forge/registry/manifest.json")).unwrap();
    let _manifest_agent =
        registry::read_manifest(&root_agent.join("forge/registry/manifest.json")).unwrap();

    // The manifest itself might not have changed status if it's not synchronized yet,
    // but the task file SHOULD have.
    let task_cli = registry::read_task(
        &root_cli.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md"),
    )
    .unwrap();
    let task_agent = registry::read_task(
        &root_agent.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md"),
    )
    .unwrap();
    assert_eq!(task_cli.status, TaskStatus::Completed);
    assert_eq!(task_agent.status, TaskStatus::Completed);

    // 3. Archival integrity
    let archive_dir_cli = root_cli.join("forge/archives/S0001-B001-T01");
    let archive_dir_agent = root_agent.join("forge/archives/S0001-B001-T01");
    assert!(archive_dir_cli.is_dir());
    assert!(archive_dir_agent.is_dir());

    let findings_cli = fs::read_to_string(archive_dir_cli.join("findings.log")).unwrap();
    let findings_agent = fs::read_to_string(archive_dir_agent.join("findings.log")).unwrap();
    assert_eq!(findings_cli, findings_agent);
    assert_eq!(findings_cli, "Test finding");
}

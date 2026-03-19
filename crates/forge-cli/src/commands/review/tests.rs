use super::*;
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::process::Command;
use tempfile::tempdir;

#[tokio::test]
async fn test_review_success() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // 1. Setup Manifest
    let reg_dir = path.join("forge/registry");
    std::fs::create_dir_all(&reg_dir).unwrap();
    let manifest = r#"{
        "project": "Test",
        "version": "0.1.0",
        "config": {
            "gates": {
                "test": { "command": "echo PASS", "dependencies": [] }
            }
        },
        "specifications": []
    }"#;
    std::fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    // 2. Setup Task
    let b_dir = reg_dir.join("blueprints/B0001/tasks");
    std::fs::create_dir_all(&b_dir).unwrap();
    let task = r#"{
        "id": "B0001-T01",
        "blueprint": "B0001",
        "title": "Test Title",
        "status": "READY",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": ["Ubiquitous: test"]
    }"#;
    std::fs::write(b_dir.join("B0001-T01.json"), task).unwrap();

    // 3. Mock git repo
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("init")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.email", "test@example.com"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.name", "test"])
        .output()
        .unwrap();
    fs::write(path.join("README.md"), "test").unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("add")
        .arg(".")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "-m", "feat(B0001-T01): initial"])
        .output()
        .unwrap();

    let result = run(path).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_review_gate_failure() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // 1. Setup Manifest with FAILING gate
    let reg_dir = path.join("forge/registry");
    std::fs::create_dir_all(&reg_dir).unwrap();
    let manifest = r#"{
        "project": "Fail",
        "version": "0.1.0",
        "config": {
            "gates": {
                "fail": { "command": "exit 1", "dependencies": [] }
            }
        },
        "specifications": []
    }"#;
    std::fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    // 2. Setup Task
    let b_dir = reg_dir.join("blueprints/B0001/tasks");
    std::fs::create_dir_all(&b_dir).unwrap();
    let task = r#"{
        "id": "B0001-T01",
        "blueprint": "B0001",
        "title": "Test Title",
        "status": "READY",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": ["Ubiquitous: test"]
    }"#;
    std::fs::write(b_dir.join("B0001-T01.json"), task).unwrap();

    // 3. Mock git
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("init")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.email", "test@example.com"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.name", "test"])
        .output()
        .unwrap();
    fs::write(path.join("README.md"), "test").unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("add")
        .arg(".")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "-m", "feat(B0001-T01): test"])
        .output()
        .unwrap();

    let res = run(path.clone()).await;
    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("Quality Gates failed")
    );
}

#[tokio::test]
async fn test_review_missing_manifest() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let result = run(path).await;
    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("Manifest not found")
    );
}

#[tokio::test]
async fn test_review_with_traceability() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // 1. Setup Manifest
    let reg_dir = path.join("forge/registry");
    std::fs::create_dir_all(&reg_dir).unwrap();
    let manifest = r#"{
        "project": "Trace",
        "version": "0.1.0",
        "config": { "gates": {} },
        "specifications": []
    }"#;
    std::fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    // 2. Setup Task
    let b_dir = reg_dir.join("blueprints/B0001/tasks");
    std::fs::create_dir_all(&b_dir).unwrap();
    let task = r#"{
        "id": "B0001-T01",
        "blueprint": "B0001",
        "title": "Test Title",
        "status": "READY",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": ["Ubiquitous: test"]
    }"#;
    std::fs::write(b_dir.join("B0001-T01.json"), task).unwrap();

    // 3. Mock git with task ID
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("init")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.email", "test@example.com"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.name", "test"])
        .output()
        .unwrap();
    fs::write(path.join("README.md"), "test").unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("add")
        .arg(".")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "-m", "feat(B0001-T01): trace test"])
        .output()
        .unwrap();

    let result = run(path).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_process_traceability() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    
    // 1. Setup git and dummy commit
    Command::new("git").arg("init").current_dir(&path).output().unwrap();
    fs::write(path.join("README.md"), "test").unwrap();
    Command::new("git").arg("add").arg(".").current_dir(&path).output().unwrap();
    Command::new("git").args(["config", "user.email", "test@example.com"]).current_dir(&path).output().unwrap();
    Command::new("git").args(["config", "user.name", "test"]).current_dir(&path).output().unwrap();
    Command::new("git").args(["commit", "-m", "feat(B0001-T01): test"]).current_dir(&path).output().unwrap();

    // 2. Setup registry
    let task_dir = path.join("forge/registry/blueprints/B0001/tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let task = forge_core::registry::Task {
        id: "B0001-T01".to_string(),
        blueprint: "B0001".to_string(),
        ..Default::default()
    };
    fs::write(task_dir.join("B0001-T01.json"), serde_json::to_string(&task).unwrap()).unwrap();

    let blueprint_path = path.join("forge/registry/blueprints/B0001/blueprint.md");
    fs::write(&blueprint_path, "# B0001\n## TECHNICAL DESIGN\n").unwrap();

    let provider = forge_core::traceability::TraceabilityProvider::new(&path);
    let result = super::traceability::process_traceability(&provider, "feat(B0001-T01): test", &path);
    assert!(result.is_ok());

    // 3. Test missing design
    fs::write(&blueprint_path, "# B0001\n").unwrap();
    let result = super::traceability::process_traceability(&provider, "feat(B0001-T01): test", &path);
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("TECHNICAL DESIGN section missing"));
}

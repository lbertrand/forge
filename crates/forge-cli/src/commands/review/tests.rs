use super::*;
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::process::Command;
use tempfile::tempdir;

#[tokio::test]
async fn test_review_success() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path();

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

    // 2. Setup Git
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
        .args(["config", "user.name", "test"])
        .output()
        .unwrap();
    std::fs::write(path.join("file.txt"), "content").unwrap();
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
        .arg("commit")
        .arg("-m")
        .arg("feat(B0001-T01): commit")
        .output()
        .unwrap();

    // 3. Setup crates directory for modularity check
    let crates_dir = path.join("crates");
    fs::create_dir_all(&crates_dir).unwrap();
    fs::write(crates_dir.join("lib.rs"), "pub fn test() {}").unwrap();

    // Create furnace lock
    fs::create_dir_all(path.join("forge/.runtime")).unwrap();
    fs::write(path.join("forge/.runtime/furnace.lock"), "1234").unwrap();

    let result = run(path.to_path_buf()).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_review_gate_failure() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path();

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

    // Create furnace lock
    let forge_dir = path.join("forge");
    std::fs::create_dir_all(forge_dir.join(".runtime")).unwrap();
    std::fs::write(forge_dir.join(".runtime/furnace.lock"), "1234").unwrap();

    let result = run(path.to_path_buf()).await;
    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("Quality Gate [fail] failed")
    );
}

#[tokio::test]
async fn test_review_missing_manifest() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // Create furnace lock
    let forge_dir = path.join("forge");
    std::fs::create_dir_all(forge_dir.join(".runtime")).unwrap();
    std::fs::write(forge_dir.join(".runtime/furnace.lock"), "1234").unwrap();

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
    let path = temp.path();

    // Setup Git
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
        .args(["config", "user.name", "test"])
        .output()
        .unwrap();

    // Create manifest
    let reg_dir = path.join("forge/registry");
    std::fs::create_dir_all(&reg_dir).unwrap();
    let manifest = r#"{
        "project": "TraceTest",
        "version": "0.1.0",
        "config": {
            "gates": {}
        },
        "specifications": [
            {
                "id": "S0001",
                "title": "Test",
                "file": "forge/specifications/S0001.md",
                "blueprint": "B0001"
            }
        ]
    }"#;
    std::fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    // Setup blueprint and task
    let b_dir = reg_dir.join("blueprints/B0001");
    std::fs::create_dir_all(b_dir.join("tasks")).unwrap();
    let t1 = r#"{
        "id": "B0001-T01",
        "blueprint": "B0001",
        "title": "Test Task",
        "status": "APPROVED",
        "ears_requirements": ["Req 1"]
    }"#;
    std::fs::write(b_dir.join("tasks/B0001-T01.json"), t1).unwrap();
    std::fs::write(b_dir.join("blueprint.md"), "# B0001\n## 2. TECHNICAL DESIGN\n## 3. VERIFICATION-FIRST DESIGN\n### 3.1 Edge Case Catalog\n").unwrap();

    // Commit
    std::fs::write(path.join("file.txt"), "content").unwrap();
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
        .arg("commit")
        .arg("-m")
        .arg("feat(B0001-T01): commit")
        .output()
        .unwrap();

    // Create furnace lock
    fs::create_dir_all(path.join("forge/.runtime")).unwrap();
    fs::write(path.join("forge/.runtime/furnace.lock"), "1234").unwrap();

    let result = run(path.to_path_buf()).await;
    assert!(result.is_ok());
}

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
            },
            "modularity": { "max_file_lines": 500 }
        },
        "specifications": [
            {
                "id": "S0001",
                "title": "S1",
                "blueprints": [
                    { "id": "B001", "title": "B1" }
                ]
            }
        ]
    }"#;
    std::fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    // 2. Setup Task and Blueprint
    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let bp_dir = reg_dir.join(format!("specifications/{}/blueprints/{}", spec_id, bp_id));
    std::fs::create_dir_all(bp_dir.join("tasks")).unwrap();
    let task = format!(
        r#"{{
        "id": "{}",
        "blueprint": "{}",
        "specification": "{}",
        "title": "Test Title",
        "status": "READY",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": ["Ubiquitous: test"]
    }}"#,
        task_id, bp_id, spec_id
    );
    std::fs::write(bp_dir.join(format!("tasks/{}.json", task_id)), task).unwrap();

    // Create pulse for T01 to set status to READY
    let pulse_dir = path.join(format!("forge/.runtime/tasks/{}", global_id));
    std::fs::create_dir_all(&pulse_dir).unwrap();
    let pulse = r#"{ "context": { "status": "READY" } }"#;
    std::fs::write(pulse_dir.join("pulse.json"), pulse).unwrap();
    std::fs::write(
        bp_dir.join("blueprint.md"),
        "# B001\n## 2. FUNCTIONAL REQUIREMENTS\n- Ubiquitous: test\n## TECHNICAL DESIGN\n",
    )
    .unwrap();
    std::fs::write(
        reg_dir.join(format!("specifications/{}/specification.md", spec_id)),
        "# S1",
    )
    .unwrap();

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
        .args(["config", "user.email", "t@e.com"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.name", "t"])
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
        .args(["commit", "-m", &format!("feat({}): initial", global_id)])
        .output()
        .unwrap();

    let result = run(path).await;
    assert!(result.is_ok(), "Result error: {:?}", result.err());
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
            },
            "modularity": { "max_file_lines": 500 }
        },
        "specifications": [
            {
                "id": "S0001", "title": "S1", "blueprints":
 [ { "id": "B001", "title": "B1" } ]
            }
        ]
    }"#;
    std::fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);
    let bp_dir = reg_dir.join(format!("specifications/{}/blueprints/{}", spec_id, bp_id));
    std::fs::create_dir_all(bp_dir.join("tasks")).unwrap();
    std::fs::write(
        bp_dir.join(format!("tasks/{}.json", task_id)),
        r#"{"id":"T01","blueprint":"B001","specification":"S0001","title":"Test"}"#,
    )
    .unwrap();

    // Create pulse for T01 to set status to READY
    let pulse_dir = path.join(format!("forge/.runtime/tasks/{}", global_id));
    std::fs::create_dir_all(&pulse_dir).unwrap();
    let pulse = r#"{ "context": { "status": "READY" } }"#;
    std::fs::write(pulse_dir.join("pulse.json"), pulse).unwrap();
    std::fs::write(bp_dir.join("blueprint.md"), "# B001\n## TECHNICAL DESIGN\n").unwrap();
    std::fs::write(
        reg_dir.join(format!("specifications/{}/specification.md", spec_id)),
        "# S1",
    )
    .unwrap();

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
        .args(["config", "user.email", "t@e.com"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.name", "t"])
        .output()
        .unwrap();
    fs::write(path.join("a"), "a").unwrap();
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
        .args(["commit", "-m", &format!("feat({}): test", global_id)])
        .output()
        .unwrap();

    let res = run(path.clone()).await;
    assert!(res.is_err());
    let err = res.unwrap_err().to_string();
    assert!(
        err.contains("Quality Gates failed"),
        "Actual error: {}",
        err
    );
}

#[tokio::test]
async fn test_process_traceability() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let global_id = "S0001-B001-T01";

    // 1. Setup git and dummy commit
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("init")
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
        .args(["config", "user.email", "t@e.com"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.name", "t"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "-m", &format!("feat({}): test", global_id)])
        .output()
        .unwrap();

    // 2. Setup registry
    let task_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let task = forge_core::registry::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        ..Default::default()
    };
    let task_json = serde_json::json!({
        "id": task.id,
        "blueprint": task.blueprint,
        "specification": task.specification,
        "title": "Test Task",
        "status": "PENDING",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": ["Requirement 1"]
    });
    fs::write(
        task_dir.join("T01.json"),
        serde_json::to_string(&task_json).unwrap(),
    )
    .unwrap();

    let blueprint_path =
        path.join("forge/registry/specifications/S0001/blueprints/B001/blueprint.md");
    fs::write(&blueprint_path, "# B001\n## TECHNICAL DESIGN\n").unwrap();

    let provider = forge_core::traceability::TraceabilityProvider::new(&path);
    let result = super::traceability::process_traceability(
        &provider,
        &format!("feat({}): test", global_id),
        &path,
    );
    assert!(result.is_ok(), "Result error: {:?}", result.err());
}

#[tokio::test]
async fn test_process_traceability_invalid_id_parts() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let provider = forge_core::traceability::TraceabilityProvider::new(path);
    // trace_commit will fail here because S0001-B001 doesn't have -T
    let result =
        super::traceability::process_traceability(&provider, "feat(S0001-B001): missing T", path);
    assert!(result.is_err());
    // Wording from trace_commit
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("No valid Global Task ID")
    );
}

#[tokio::test]
async fn test_process_traceability_missing_technical_design() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    let global_id = "S0001-B001-T01";

    // Setup git
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("init")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.email", "t@e.com"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.name", "t"])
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
        .args(["commit", "-m", &format!("feat({}): test", global_id)])
        .output()
        .unwrap();

    // Setup registry WITH task definition
    let spec_dir = path.join("forge/registry/specifications/S0001");
    let bp_dir = spec_dir.join("blueprints/B001");
    let task_dir = bp_dir.join("tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let task = forge_core::registry::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        title: "Test".to_string(),
        ..Default::default()
    };
    let task_json = serde_json::json!({
        "id": task.id,
        "blueprint": task.blueprint,
        "specification": task.specification,
        "title": "Test Task",
        "status": "PENDING",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": ["Requirement 1"]
    });
    fs::write(
        task_dir.join("T01.json"),
        serde_json::to_string(&task_json).unwrap(),
    )
    .unwrap();

    // Setup manifest (required for read_task -> get_task_status)
    let manifest = r#"{"project":"Test","version":"0.1.0","specifications":[]}"#;
    fs::write(path.join("forge/registry/manifest.json"), manifest).unwrap();

    // Setup blueprint WITHOUT technical design
    fs::write(
        bp_dir.join("blueprint.md"),
        "# B001\nNo technical design here",
    )
    .unwrap();

    let provider = forge_core::traceability::TraceabilityProvider::new(&path);
    let result = super::traceability::process_traceability(
        &provider,
        &format!("feat({}): test", global_id),
        &path,
    );
    assert!(
        result.is_err(),
        "Should have failed for missing Technical Design"
    );
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("TECHNICAL DESIGN section missing"),
        "Actual error: {}",
        err_msg
    );
}

#[tokio::test]
async fn test_process_traceability_bdd_failure() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    let global_id = "S0001-B001-T01";

    // Setup git
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("init")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.email", "t@e.com"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.name", "t"])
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
        .args(["commit", "-m", &format!("feat({}): test", global_id)])
        .output()
        .unwrap();

    // Setup registry WITH task definition
    let spec_dir = path.join("forge/registry/specifications/S0001");
    let bp_dir = spec_dir.join("blueprints/B001");
    let task_dir = bp_dir.join("tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let task = forge_core::registry::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        title: "Test".to_string(),
        ..Default::default()
    };
    let task_json = serde_json::json!({
        "id": task.id,
        "blueprint": task.blueprint,
        "specification": task.specification,
        "title": "Test Task",
        "status": "PENDING",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": ["Requirement 1"]
    });
    fs::write(
        task_dir.join("T01.json"),
        serde_json::to_string(&task_json).unwrap(),
    )
    .unwrap();

    // Setup manifest
    let manifest = r#"{"project":"Test","version":"0.1.0","specifications":[]}"#;
    fs::write(path.join("forge/registry/manifest.json"), manifest).unwrap();

    // Setup blueprint WITH INVALID BDD
    // BDD scenarios must follow GIVEN/WHEN/THEN and be in 3.1
    fs::write(
        bp_dir.join("blueprint.md"),
        "# B001\n## 3. BDD SCENARIOS\n### 3.1 Scenarios\n- GIVEN invalid\n## TECHNICAL DESIGN\n",
    )
    .unwrap();

    let provider = forge_core::traceability::TraceabilityProvider::new(&path);
    let result = super::traceability::process_traceability(
        &provider,
        &format!("feat({}): test", global_id),
        &path,
    );
    assert!(result.is_err(), "Should have failed for invalid BDD");
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("BDD Scenario check failed"),
        "Actual error: {}",
        err_msg
    );
}

#[tokio::test]
async fn test_process_traceability_no_id() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let provider = forge_core::traceability::TraceabilityProvider::new(path);
    let result = super::traceability::process_traceability(&provider, "no id", path);
    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("No valid Global Task ID")
    );
}

#[tokio::test]
async fn test_review_no_manifest() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let res = run(temp.path().to_path_buf()).await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("Manifest not found"));
}

#[tokio::test]
async fn test_review_traceability_warning() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // 1. Setup Manifest
    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let manifest = r#"{
        "project": "Warning",
        "version": "0.1.0",
        "config": {
            "gates": {},
            "modularity": { "max_file_lines": 500 }
        },
        "specifications": []
    }"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    // 2. Setup git with a commit that has NO traceable requirements (invalid ID)
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("init")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.email", "t@e.com"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.name", "t"])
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
        .args(["commit", "-m", "feat(S1-B1-T1): non-existent task"])
        .output()
        .unwrap();

    // Should return Err because of traceability failure
    let res = run(path).await;
    assert!(res.is_err());
}

#[tokio::test]
async fn test_review_modularity_violation() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // 1. Setup Manifest with 1 line limit
    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let manifest = r#"{
        "project": "Mod",
        "version": "0.1.0",
        "config": {
            "gates": {},
            "modularity": { "max_file_lines": 1 }
        },
        "specifications": []
    }"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    // 2. Create a "long" file
    let crates_dir = path.join("crates/test/src");
    fs::create_dir_all(&crates_dir).unwrap();
    fs::write(crates_dir.join("long.rs"), "line1\nline2\nline3\n").unwrap();

    // 3. Git setup
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("init")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.email", "t@e.com"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.name", "t"])
        .output()
        .unwrap();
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
        .args(["commit", "-m", "feat(S1-B1-T1): test"])
        .output()
        .unwrap();

    let res = run(path).await;
    assert!(res.is_err());
}

#[test]
fn test_check_modularity_basic() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let crates_dir = path.join("crates/test_crate/src");
    fs::create_dir_all(&crates_dir).unwrap();
    fs::write(crates_dir.join("lib.rs"), "fn test() {}").unwrap();

    let count = modularity::check_modularity(path, 100).unwrap();
    assert_eq!(count, 1);
}

#[test]
fn test_check_modularity_no_crates() {
    let temp = tempdir().unwrap();
    let count = modularity::check_modularity(temp.path(), 100).unwrap();
    assert_eq!(count, 0);
}

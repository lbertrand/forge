use crate::tools::registry::call_tool;
use forge_core::registry::{Manifest, SpecificationEntry, Task};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_write_manifest_via_global_dispatcher() {
    let temp = tempdir().unwrap();
    // Use the main dispatcher, not registry::call_tool
    let res =
        crate::tools::call_tool("write_manifest", &json!({"manifest": {}}), temp.path()).await;
    assert!(res["isError"].as_bool().unwrap());
    assert_eq!(res["content"][0]["text"], "TOOL_REMOVED");
}

#[tokio::test]
async fn test_patch_manifest_blueprint_status_restricted() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let manifest_path = root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    fs::write(
        &manifest_path,
        r#"{"project":"Test","version":"0.1.0","config":{},"specifications":[{"id":"S1","title":"S1","blueprints":[{"id":"B1","title":"B1","tasks":[]}]}]}"#,
    )
    .unwrap();

    // JSON patch on blueprint status (restricted)
    let res = call_tool(
        "patch_manifest",
        &json!({"patch": [{"op": "replace", "path": "/specifications/0/blueprints/0/status", "value": "APPROVED"}]}),
        root,
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("RESTRICTED_PATH")
    );
}

#[tokio::test]
async fn test_patch_manifest_task_status_restricted() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let manifest_path = root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    fs::write(
        &manifest_path,
        r#"{"project":"Test","version":"0.1.0","config":{},"specifications":[{"id":"S1","title":"S1","blueprints":[{"id":"B1","title":"B1","tasks":[{"id":"T1","title":"T1","status":"PENDING"}]}]}]}"#,
    )
    .unwrap();

    // JSON patch on task status in manifest (restricted per S0012 2.1)
    let res = call_tool(
        "patch_manifest",
        &json!({"patch": [{"op": "replace", "path": "/specifications/0/blueprints/0/tasks/0/status", "value": "APPROVED"}]}),
        root,
    )
    .await;

    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("RESTRICTED_PATH")
    );
}

#[tokio::test]
async fn test_read_manifest_with_effective_status() {
    let temp = tempdir().unwrap();
    let manifest_path = temp.path().join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();

    let manifest = Manifest {
        project: "Test".to_string(),
        version: "0.1.0".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            title: "S1".to_string(),
            blueprints: vec![forge_core::registry::BlueprintEntry {
                id: "B001".to_string(),
                title: "B1".to_string(),
                tasks: vec![],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let res = call_tool("read_manifest", &json!({}), temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());
    let text = res["content"][0]["text"].as_str().unwrap();
    let val: serde_json::Value = serde_json::from_str(text).unwrap();

    assert_eq!(val["specifications"][0]["id"], "S0001");
    // Computed status for empty blueprint is DRAFT
    assert_eq!(val["specifications"][0]["effective_status"], "DRAFT");
    assert_eq!(val["specifications"][0]["blueprints"][0]["id"], "B001");
    assert_eq!(
        val["specifications"][0]["blueprints"][0]["effective_status"],
        "DRAFT"
    );
}

#[tokio::test]
async fn test_read_gates() {
    let temp = tempdir().unwrap();
    let manifest_path = temp.path().join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();

    let manifest_json = json!({
        "project": "Test",
        "version": "0.1.0",
        "config": {
            "gates": {
                "test": {
                    "command": "cargo test"
                }
            }
        },
        "specifications": []
    });
    std::fs::write(&manifest_path, manifest_json.to_string()).unwrap();

    let res = call_tool("read_gates", &json!({}), temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());
    let text = res["content"][0]["text"].as_str().unwrap();
    let gates: serde_json::Value = serde_json::from_str(text).unwrap();

    assert_eq!(gates["test"]["command"], "cargo test");
}

#[tokio::test]
async fn test_write_manifest_removed() {
    let temp = tempdir().unwrap();
    let res = call_tool("write_manifest", &json!({"manifest": {}}), temp.path()).await;
    assert!(res["isError"].as_bool().unwrap());
    assert_eq!(res["content"][0]["text"], "TOOL_REMOVED");
}

#[tokio::test]
async fn test_read_specification() {
    let temp = tempdir().unwrap();
    let manifest_path = temp.path().join("forge/registry/manifest.json");
    let spec_dir = temp.path().join("forge/registry/specifications/S0001");
    std::fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    std::fs::create_dir_all(&spec_dir).unwrap();

    let manifest = Manifest {
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            title: "T".to_string(),
            blueprints: vec![],
            ..Default::default()
        }],
        ..Default::default()
    };
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();
    std::fs::write(spec_dir.join("specification.md"), "# Spec Content").unwrap();

    let res = call_tool(
        "read_specification",
        &json!({ "specification_id": "S0001" }),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);
    assert_eq!(
        res["content"][0]["text"].as_str().unwrap(),
        "# Spec Content"
    );
}

#[tokio::test]
async fn test_read_blueprint_doc() {
    let temp = tempdir().unwrap();
    let bp_dir = temp
        .path()
        .join("forge/registry/specifications/S0001/blueprints/B001");
    std::fs::create_dir_all(&bp_dir).unwrap();
    std::fs::write(bp_dir.join("blueprint.md"), "# Design").unwrap();

    let res = call_tool(
        "read_blueprint",
        &json!({ "specification_id": "S0001", "blueprint_id": "B001" }),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert_eq!(res["content"][0]["text"].as_str().unwrap(), "# Design");
}

#[tokio::test]
async fn test_read_task() {
    let temp = tempdir().unwrap();
    setup_task(&temp, "READY");

    let res = call_tool(
        "read_task",
        &json!({ "specification_id": "S0001", "blueprint_id": "B001", "task_id": "T01" }),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    let text = res["content"][0]["text"].as_str().unwrap();
    let task: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(task["id"], "T01");
    assert_eq!(task["status"], "READY");
}

#[tokio::test]
async fn test_transition_task_success() {
    let temp = tempdir().unwrap();
    setup_task(&temp, "READY");

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "READY",
            "to_status": "IN_PROGRESS",
            "role": "FOREMAN"
        }),
        temp.path(),
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("transitioned from READY to IN_PROGRESS")
    );

    // Verify status via read_task
    let read_res = call_tool(
        "read_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01"
        }),
        temp.path(),
    )
    .await;
    let task_text = read_res["content"][0]["text"].as_str().unwrap();
    let task: serde_json::Value = serde_json::from_str(task_text).unwrap();
    assert_eq!(task["status"], "IN_PROGRESS");
}

#[tokio::test]
async fn test_transition_task_invalid_transition() {
    let temp = tempdir().unwrap();
    let task_dir = temp
        .path()
        .join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let task = json!({
        "id": "T01",
        "blueprint": "B001",
        "specification": "S0001",
        "title": "T01",
        "status": "READY",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": []
    });
    fs::write(task_dir.join("T01.json"), task.to_string()).unwrap();

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "READY",
            "to_status": "COMPLETED",
            "role": "FOREMAN"
        }),
        temp.path(),
    )
    .await;

    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("INVALID_TRANSITION")
    );
}

#[tokio::test]
async fn test_transition_task_status_mismatch() {
    let temp = tempdir().unwrap();
    setup_task(&temp, "IN_PROGRESS");

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "READY",
            "to_status": "IN_PROGRESS",
            "role": "FOREMAN"
        }),
        temp.path(),
    )
    .await;

    assert!(
        res["isError"].as_bool().unwrap(),
        "Should be error, got: {:?}",
        res
    );
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("STATUS_MISMATCH")
    );
}

#[tokio::test]
async fn test_transition_task_role_violation() {
    let temp = tempdir().unwrap();
    let task_dir = temp
        .path()
        .join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let task = json!({
        "id": "T01",
        "blueprint": "B001",
        "specification": "S0001",
        "title": "T01",
        "status": "READY",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": []
    });
    fs::write(task_dir.join("T01.json"), task.to_string()).unwrap();

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "READY",
            "to_status": "IN_PROGRESS",
            "role": "SMITH" // Smith cannot transition
        }),
        temp.path(),
    )
    .await;

    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("INVALID_TRANSITION")
    );
}

#[tokio::test]
async fn test_transition_task_approved() {
    let temp = tempdir().unwrap();
    setup_task(&temp, "PROPOSED");

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "PROPOSED",
            "to_status": "APPROVED",
            "role": "GOVERNOR"
        }),
        temp.path(),
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("transitioned from PROPOSED to APPROVED")
    );

    // Verify status via read_task
    let read_res = call_tool(
        "read_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01"
        }),
        temp.path(),
    )
    .await;
    let text = read_res["content"][0]["text"].as_str().unwrap();
    let task: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(task["status"], "APPROVED");
}

#[tokio::test]
async fn test_write_task_preserves_format() {
    let temp = tempdir().unwrap();
    let task_dir = temp
        .path()
        .join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&task_dir).unwrap();

    // 1. Create a JSON task
    let task_json_path = task_dir.join("T01.json");
    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        title: "Initial JSON".to_string(),
        ..Default::default()
    };
    fs::write(&task_json_path, serde_json::to_string(&task).unwrap()).unwrap();

    // 2. Write update via tool
    let mut updated_task_val = serde_json::to_value(&task).unwrap();
    updated_task_val["title"] = json!("Updated JSON");
    updated_task_val.as_object_mut().unwrap().remove("status");

    let res = call_tool(
        "write_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "task": updated_task_val
        }),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);

    // Verify it's still JSON and updated
    assert!(task_json_path.exists());
    let content = fs::read_to_string(&task_json_path).unwrap();
    assert!(content.contains("Updated JSON"));
}

#[tokio::test]
async fn test_invalid_json_formats() {
    let temp = tempdir().unwrap();

    // Invalid task read (missing params)
    let res = call_tool(
        "read_task",
        &json!({"specification_id": 123}), // Should be string
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_patch_manifest_restriction() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let manifest_path = root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    fs::write(
        &manifest_path,
        r#"{"project":"Test","version":"0.1.0","config":{},"specifications":[]}"#,
    )
    .unwrap();

    // 1. Patch config (permitted)
    let res = call_tool(
        "patch_manifest",
        &json!({"patch": {"config": {"modularity": {"max_file_lines": 100}}}}),
        root,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);

    // 2. Patch production_schedule (permitted)
    let res = call_tool(
        "patch_manifest",
        &json!({"patch": {"production_schedule": ["T1"]}}),
        root,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());

    // 3. Patch project (denied)
    let res = call_tool(
        "patch_manifest",
        &json!({"patch": {"project": "New Name"}}),
        root,
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("ACCESS_DENIED")
    );

    // 4. JSON Patch on specifications (permitted)
    let res = call_tool(
        "patch_manifest",
        &json!({"patch": [{"op": "add", "path": "/specifications/-", "value": {"id": "S1", "title": "New Spec"}}]}),
        root,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);
}

#[tokio::test]
async fn test_patch_manifest_status_restricted() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let manifest_path = root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    fs::write(
        &manifest_path,
        r#"{"project":"Test","version":"0.1.0","config":{},"specifications":[]}"#,
    )
    .unwrap();

    // 1. Object patch on specifications (restricted status path)
    let res = call_tool(
        "patch_manifest",
        &json!({"patch": {"specifications": []}}),
        root,
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("RESTRICTED_PATH")
    );

    // 2. JSON patch on status (restricted)
    let res = call_tool(
        "patch_manifest",
        &json!({"patch": [{"op": "replace", "path": "/specifications/0/status", "value": "APPROVED"}]}),
        root,
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("RESTRICTED_PATH")
    );
}

#[tokio::test]
async fn test_unknown_tool() {
    let temp = tempdir().unwrap();
    let res = call_tool("unknown_tool", &json!({}), temp.path()).await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Unknown registry tool")
    );
}

#[tokio::test]
async fn test_read_manifest_fail() {
    let temp = tempdir().unwrap();
    let res = call_tool("read_manifest", &json!({}), temp.path()).await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Error reading manifest")
    );
}

#[tokio::test]
async fn test_read_specification_fail() {
    let temp = tempdir().unwrap();
    let res = call_tool(
        "read_specification",
        &json!({"specification_id": "MISSING"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Error reading spec")
    );
}

#[tokio::test]
async fn test_write_specification_success() {
    let temp = tempdir().unwrap();
    let res = call_tool(
        "write_specification",
        &json!({"specification_id": "S1", "content": "# S1"}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(
        temp.path()
            .join("forge/registry/specifications/S1/specification.md")
            .exists()
    );
}

#[tokio::test]
async fn test_read_blueprint_fail() {
    let temp = tempdir().unwrap();
    let res = call_tool(
        "read_blueprint",
        &json!({"specification_id": "S1", "blueprint_id": "B1"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Error reading blueprint")
    );
}

#[tokio::test]
async fn test_write_blueprint_success() {
    let temp = tempdir().unwrap();
    let res = call_tool(
        "write_blueprint",
        &json!({"specification_id": "S1", "blueprint_id": "B1", "content": "# B1"}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(
        temp.path()
            .join("forge/registry/specifications/S1/blueprints/B1/blueprint.md")
            .exists()
    );
}

#[tokio::test]
async fn test_registry_tool_missing_params() {
    let temp = tempdir().unwrap();

    // read_specification
    let res = call_tool("read_specification", &json!({}), temp.path()).await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Missing required parameter: specification_id")
    );

    // write_specification
    let res = call_tool(
        "write_specification",
        &json!({"specification_id": "S1"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Missing required parameter: content")
    );

    let res = call_tool("write_specification", &json!({"content": "#"}), temp.path()).await;
    assert!(res["isError"].as_bool().unwrap());

    // read_blueprint
    let res = call_tool(
        "read_blueprint",
        &json!({"specification_id": "S1"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Missing required parameter: blueprint_id")
    );

    let res = call_tool(
        "read_blueprint",
        &json!({"blueprint_id": "B1"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());

    // write_blueprint
    let res = call_tool(
        "write_blueprint",
        &json!({"specification_id": "S1"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Missing required parameter: blueprint_id")
    );

    let res = call_tool(
        "write_blueprint",
        &json!({"specification_id": "S1", "blueprint_id": "B1"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Missing required parameter: content")
    );

    // read_task
    let res = call_tool("read_task", &json!({"specification_id": "S1"}), temp.path()).await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Missing required parameter: blueprint_id")
    );

    let res = call_tool(
        "read_task",
        &json!({"specification_id": "S1", "blueprint_id": "B1"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Missing required parameter: task_id")
    );

    // write_task
    let res = call_tool(
        "write_task",
        &json!({"specification_id": "S1"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());

    let res = call_tool(
        "write_task",
        &json!({"specification_id": "S1", "blueprint_id": "B1", "task_id": "T1"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Invalid task format")
    );
}

#[tokio::test]
async fn test_write_task_status_lock() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let task_dir = root.join("forge/registry/specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let task_path = task_dir.join("T1.json");

    let res = call_tool(
        "write_task",
        &json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "task": {
                "id": "T1",
                "blueprint": "B1",
                "specification": "S1",
                "title": "T",
                "status": "COMPLETED",
                "depends_on": [],
                "blocks": [],
                "ears_requirements": []
            }
        }),
        root,
    )
    .await;

    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("STATUS_FIELD_LOCKED")
    );
    assert!(!task_path.exists());
}

#[tokio::test]
async fn test_write_task_fail_io() {
    let temp = tempdir().unwrap();
    let task = Task {
        id: "T1".to_string(),
        ..Default::default()
    };

    // Try to write to a path that is a directory
    let spec_dir = temp
        .path()
        .join("forge/registry/specifications/S1/blueprints/B1/tasks");
    std::fs::create_dir_all(&spec_dir).unwrap();
    std::fs::create_dir(spec_dir.join("T1.json")).unwrap();

    let mut task_val = serde_json::to_value(&task).unwrap();
    task_val.as_object_mut().unwrap().remove("status");

    let res = call_tool(
        "write_task",
        &json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "task": task_val
        }),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Error writing task")
    );
}

#[tokio::test]
async fn test_write_specification_fail_io() {
    let temp = tempdir().unwrap();
    // Create a file where a directory should be
    std::fs::create_dir_all(temp.path().join("forge/registry/specifications")).unwrap();
    std::fs::write(temp.path().join("forge/registry/specifications/S1"), "").unwrap();

    let res = call_tool(
        "write_specification",
        &json!({"specification_id": "S1", "content": "#"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Error writing spec")
    );
}

#[tokio::test]
async fn test_write_blueprint_fail_io() {
    let temp = tempdir().unwrap();
    // Create a file where a directory should be
    std::fs::create_dir_all(
        temp.path()
            .join("forge/registry/specifications/S1/blueprints"),
    )
    .unwrap();
    std::fs::write(
        temp.path()
            .join("forge/registry/specifications/S1/blueprints/B1"),
        "",
    )
    .unwrap();

    let res = call_tool(
        "write_blueprint",
        &json!({"specification_id": "S1", "blueprint_id": "B1", "content": "#"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Error writing blueprint")
    );
}

#[tokio::test]
async fn test_patch_tools_success() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    // 1. patch_manifest (permitted path)
    let manifest_path = root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    fs::write(&manifest_path, r#"{"project":"Initial","version":"0.1.0","config":{"gates":{},"modularity":{"max_file_lines":500}},"specifications":[]}"#).unwrap();

    let res = call_tool(
        "patch_manifest",
        &json!({"patch": {"config": {"modularity": {"max_file_lines": 600}}}}),
        root,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);

    // 2. patch_task
    let task_dir = root.join("forge/registry/specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let task_path = task_dir.join("T1.json");
    fs::write(&task_path, r#"{"id":"T1","blueprint":"B1","specification":"S1","title":"T","status":"READY","depends_on":[],"blocks":[],"ears_requirements":[]}"#).unwrap();

    let res = call_tool(
        "patch_task",
        &json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "patch": {"title": "Updated"}
        }),
        root,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_patch_tools_missing_params() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let cases = vec![
        ("patch_manifest", json!({})),
        ("patch_task", json!({"specification_id": "S1"})),
        (
            "patch_task",
            json!({"specification_id": "S1", "blueprint_id": "B1"}),
        ),
        (
            "patch_task",
            json!({"specification_id": "S1", "blueprint_id": "B1", "task_id": "T1"}),
        ),
    ];

    for (tool, params) in cases {
        let res = call_tool(tool, &params, root).await;
        assert!(
            res["isError"].as_bool().unwrap(),
            "Tool {} should have failed with params {}",
            tool,
            params
        );
    }
}

#[tokio::test]
async fn test_patch_task_schema_violation() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    // 1. Create task JSON
    let task_dir = root.join("forge/registry/specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let task_path = task_dir.join("T1.json");
    let initial_task = r#"{"id":"T1","blueprint":"B1","specification":"S1","title":"Initial","status":"READY","depends_on":[],"blocks":[],"ears_requirements":[]}"#;
    fs::write(&task_path, initial_task).unwrap();

    // 2. Create schema in forge/assets/schemas/task.json
    let schema_dir = root.join("forge/assets/schemas");
    fs::create_dir_all(&schema_dir).unwrap();
    let task_schema = json!({
        "type": "object",
        "required": ["id", "status"],
        "properties": {
            "id": { "type": "string" },
            "status": { "type": "string", "enum": ["READY", "IN_PROGRESS", "COMPLETED"] }
        }
    });
    fs::write(schema_dir.join("task.json"), task_schema.to_string()).unwrap();

    // 3. Attempt invalid patch (id as integer)
    let res = call_tool(
        "patch_task",
        &json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "patch": {"id": 123}
        }),
        root,
    )
    .await;

    // 4. Verify failure
    assert!(
        res["isError"].as_bool().unwrap(),
        "Patch should have failed due to schema violation"
    );
    let error_msg = res["content"][0]["text"].as_str().unwrap();
    assert!(
        error_msg.contains("Validation failed for task"),
        "Error message should contain validation failure: {}",
        error_msg
    );
    assert!(
        error_msg.contains("123 is not of type \"string\""),
        "Error message should mention the type mismatch: {}",
        error_msg
    );

    // 5. Verify file on disk is unchanged
    let final_content = fs::read_to_string(&task_path).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&final_content).unwrap()["status"],
        "READY"
    );
}

#[tokio::test]
async fn test_patch_manifest_schema_violation() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    // 1. Create manifest JSON
    let manifest_path = root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    fs::write(&manifest_path, r#"{"project":"Initial","version":"0.1.0","config":{"gates":{},"modularity":{"max_file_lines":500}},"specifications":[]}"#).unwrap();

    // 2. Create schema
    let schema_dir = root.join("forge/assets/schemas");
    fs::create_dir_all(&schema_dir).unwrap();
    let manifest_schema = json!({
        "type": "object",
        "properties": {
            "config": {
                "type": "object",
                "properties": {
                    "modularity": {
                        "type": "object",
                        "properties": {
                            "max_file_lines": { "type": "integer", "minimum": 100 }
                        }
                    }
                }
            }
        }
    });
    fs::write(
        schema_dir.join("manifest.json"),
        manifest_schema.to_string(),
    )
    .unwrap();

    // 3. Attempt invalid patch (max_file_lines too small)
    let res = call_tool(
        "patch_manifest",
        &json!({"patch": {"config": {"modularity": {"max_file_lines": 50}}}}),
        root,
    )
    .await;

    // 4. Verify failure
    assert!(res["isError"].as_bool().unwrap(), "Error: {:?}", res);
    let error_msg = res["content"][0]["text"].as_str().unwrap();
    assert!(error_msg.contains("Validation failed for manifest"));
    assert!(error_msg.contains("is less than the minimum of 100"));

    // 5. Verify file remains unchanged
    let final_content = fs::read_to_string(&manifest_path).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&final_content).unwrap()["config"]["modularity"]
            ["max_file_lines"],
        500
    );
}

#[tokio::test]
async fn test_patch_task_rfc6902_success() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let task_dir = root.join("forge/registry/specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let task_path = task_dir.join("T1.json");
    fs::write(&task_path, r#"{"id":"T1","blueprint":"B1","specification":"S1","title":"T","status":"READY","depends_on":["T01"],"blocks":[],"ears_requirements":[]}"#).unwrap();

    let res = call_tool(
        "patch_task",
        &json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "patch": [
                { "op": "add", "path": "/depends_on/-", "value": "T02" }
            ]
        }),
        root,
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);

    let content = fs::read_to_string(&task_path).unwrap();
    let updated: serde_json::Value = serde_json::from_str(&content).unwrap();
    assert_eq!(updated["depends_on"], json!(["T01", "T02"]));
}

#[tokio::test]
async fn test_patch_task_rfc6902_status_promotion_fails() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let task_dir = root.join("forge/registry/specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let task_path = task_dir.join("T1.json");
    fs::write(&task_path, r#"{"id":"T1","blueprint":"B1","specification":"S1","title":"T","status":"READY","depends_on":[],"blocks":[],"ears_requirements":[]}"#).unwrap();

    // Direct status modification via patch_task is prohibited
    let res = call_tool(
        "patch_task",
        &json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "patch": [
                { "op": "replace", "path": "/status", "value": "IN_PROGRESS" }
            ]
        }),
        root,
    )
    .await;

    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("STATUS_FIELD_LOCKED")
    );
}

#[tokio::test]
async fn test_patch_task_status_lock_object() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let task_dir = root.join("forge/registry/specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let task_path = task_dir.join("T1.json");
    fs::write(&task_path, r#"{"id":"T1","blueprint":"B1","specification":"S1","title":"T","status":"READY","depends_on":[],"blocks":[],"ears_requirements":[]}"#).unwrap();

    let res = call_tool(
        "patch_task",
        &json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "patch": {"status": "IN_PROGRESS"}
        }),
        root,
    )
    .await;

    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("STATUS_FIELD_LOCKED")
    );
}

#[tokio::test]
async fn test_write_task_self_reference() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let task_dir = root.join("forge/registry/specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&task_dir).unwrap();

    let res = call_tool(
        "write_task",
        &json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "task": {
                "id": "T1",
                "blueprint": "B1",
                "specification": "S1",
                "title": "T",
                "depends_on": [],
                "blocks": ["T1"],
                "ears_requirements": []
            }
        }),
        root,
    )
    .await;

    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("SELF_REFERENCE")
    );
}

#[tokio::test]
async fn test_write_task_duplicate_dependency() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let task_dir = root.join("forge/registry/specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&task_dir).unwrap();
    fs::write(task_dir.join("T0.json"), "{}").unwrap();

    let res = call_tool(
        "write_task",
        &json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "task": {
                "id": "T1",
                "blueprint": "B1",
                "specification": "S1",
                "title": "T",
                "depends_on": ["T0", "T0"],
                "blocks": [],
                "ears_requirements": []
            }
        }),
        root,
    )
    .await;

    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("DUPLICATE_DEPENDENCY")
    );
}

#[tokio::test]
async fn test_write_task_dangling_reference() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let task_dir = root.join("forge/registry/specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&task_dir).unwrap();

    let res = call_tool(
        "write_task",
        &json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "task": {
                "id": "T1",
                "blueprint": "B1",
                "specification": "S1",
                "title": "T",
                "depends_on": ["MISSING"],
                "blocks": [],
                "ears_requirements": []
            }
        }),
        root,
    )
    .await;

    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("DANGLING_REFERENCE")
    );
}

#[tokio::test]
async fn test_patch_task_rfc6902_test_failure() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let task_dir = root.join("forge/registry/specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let task_path = task_dir.join("T1.json");
    fs::write(&task_path, r#"{"id":"T1","blueprint":"B1","specification":"S1","title":"T","status":"READY","depends_on":[],"blocks":[],"ears_requirements":[]}"#).unwrap();

    let res = call_tool(
        "patch_task",
        &json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "patch": [
                { "op": "test", "path": "/status", "value": "WRONG" },
                { "op": "replace", "path": "/status", "value": "IN_PROGRESS" }
            ]
        }),
        root,
    )
    .await;

    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("STATUS_FIELD_LOCKED")
    );
}

#[tokio::test]
async fn test_patch_task_field_not_found_success() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let task_dir = root.join("forge/registry/specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let task_path = task_dir.join("T1.json");
    fs::write(&task_path, r#"{"id":"T1","blueprint":"B1","specification":"S1","title":"T","status":"READY","depends_on":[],"blocks":[],"ears_requirements":[]}"#).unwrap();

    let res = call_tool(
        "patch_task",
        &json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "patch": {"non_existent_field.subfield": "value"}
        }),
        root,
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap());

    let content = fs::read_to_string(&task_path).unwrap();
    let updated: serde_json::Value = serde_json::from_str(&content).unwrap();
    assert_eq!(updated["non_existent_field"]["subfield"], "value");
}

fn setup_task(temp: &tempfile::TempDir, status: &str) {
    let task_dir = temp
        .path()
        .join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let task = json!({
        "id": "T01",
        "blueprint": "B001",
        "specification": "S0001",
        "title": "T01",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": []
    });
    fs::write(task_dir.join("T01.json"), task.to_string()).unwrap();

    // Write initial status to pulse
    let pulse_dir = temp.path().join("forge/.runtime/tasks/S0001-B001-T01");
    fs::create_dir_all(&pulse_dir).unwrap();
    let status_enum = match status {
        "READY" => forge_core::registry::TaskStatus::Ready,
        "IN_PROGRESS" => forge_core::registry::TaskStatus::InProgress,
        "REVIEW" => forge_core::registry::TaskStatus::Review,
        "PROPOSED" => forge_core::registry::TaskStatus::Proposed,
        "APPROVED" => forge_core::registry::TaskStatus::Approved,
        "COMPLETED" => forge_core::registry::TaskStatus::Completed,
        "STUCK" => forge_core::registry::TaskStatus::Stuck,
        "DEPRECATED" => forge_core::registry::TaskStatus::Deprecated,
        "DEAD-LETTER" => forge_core::registry::TaskStatus::DeadLetter,
        _ => forge_core::registry::TaskStatus::Pending,
    };
    let extra = BTreeMap::new();

    let pulse = forge_core::registry::TaskPulse {
        context: Some(forge_core::registry::PulseContext {
            status: Some(status_enum),
            extra,
            ..Default::default()
        }),
        ..Default::default()
    };
    fs::write(
        pulse_dir.join("pulse.json"),
        serde_json::to_string(&pulse).unwrap(),
    )
    .unwrap();
}

#[tokio::test]
async fn test_transition_ready_to_inprogress_foreman() {
    let temp = tempdir().unwrap();
    setup_task(&temp, "READY");

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "READY",
            "to_status": "IN_PROGRESS",
            "role": "FOREMAN"
        }),
        temp.path(),
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);

    // Verify status via read_task
    let read_res = call_tool(
        "read_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01"
        }),
        temp.path(),
    )
    .await;
    let task_text = read_res["content"][0]["text"].as_str().unwrap();
    let task: serde_json::Value = serde_json::from_str(task_text).unwrap();
    assert_eq!(task["status"], "IN_PROGRESS");
}

#[tokio::test]
async fn test_transition_ready_to_inprogress_no_role_fails() {
    let temp = tempdir().unwrap();
    setup_task(&temp, "READY");

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "READY",
            "to_status": "IN_PROGRESS"
        }),
        temp.path(),
    )
    .await;

    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("INVALID_TRANSITION")
    );
}

#[tokio::test]
async fn test_transition_inprogress_to_review_foreman() {
    let temp = tempdir().unwrap();
    setup_task(&temp, "IN_PROGRESS");

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "IN_PROGRESS",
            "to_status": "REVIEW",
            "role": "FOREMAN"
        }),
        temp.path(),
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_transition_review_to_approved_chief() {
    let temp = tempdir().unwrap();
    setup_task(&temp, "REVIEW");

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "REVIEW",
            "to_status": "APPROVED",
            "role": "CHIEF"
        }),
        temp.path(),
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_transition_proposed_to_approved_governor() {
    let temp = tempdir().unwrap();
    setup_task(&temp, "PROPOSED");

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "PROPOSED",
            "to_status": "APPROVED",
            "role": "GOVERNOR"
        }),
        temp.path(),
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_transition_any_to_dead_letter_governor() {
    let temp = tempdir().unwrap();
    setup_task(&temp, "IN_PROGRESS");

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "IN_PROGRESS",
            "to_status": "DEAD-LETTER",
            "role": "GOVERNOR"
        }),
        temp.path(),
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_transition_any_to_deprecated_governor() {
    let temp = tempdir().unwrap();
    setup_task(&temp, "READY");

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "READY",
            "to_status": "DEPRECATED",
            "role": "GOVERNOR"
        }),
        temp.path(),
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_transition_task_concurrency() {
    let temp = tempdir().unwrap();
    setup_task(&temp, "IN_PROGRESS");

    let root = temp.path().to_path_buf();
    let mut handles = vec![];

    for _ in 0..10 {
        let root = root.clone();
        handles.push(tokio::spawn(async move {
            call_tool(
                "transition_task",
                &json!({
                    "specification_id": "S0001",
                    "blueprint_id": "B001",
                    "task_id": "T01",
                    "from_status": "IN_PROGRESS",
                    "to_status": "REVIEW",
                    "role": "FOREMAN"
                }),
                &root,
            )
            .await
        }));
    }

    let mut success_count = 0;
    let mut mismatch_count = 0;

    for handle in handles {
        let res = handle.await.unwrap();
        if !res["isError"].as_bool().unwrap() {
            success_count += 1;
        } else {
            let error_msg = res["content"][0]["text"].as_str().unwrap();
            if error_msg.contains("STATUS_MISMATCH") {
                mismatch_count += 1;
            }
        }
    }

    assert_eq!(success_count, 1, "Exactly one transition should succeed");
    assert_eq!(
        mismatch_count, 9,
        "Remaining transitions should fail with STATUS_MISMATCH"
    );

    // Verify status via read_task
    let res = call_tool(
        "read_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01"
        }),
        &root,
    )
    .await;
    let text = res["content"][0]["text"].as_str().unwrap();
    let task: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(task["status"], "REVIEW");
}

#[tokio::test]
async fn test_transition_review_to_ready_chief() {
    let temp = tempdir().unwrap();
    setup_task(&temp, "REVIEW");

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "REVIEW",
            "to_status": "READY",
            "role": "CHIEF"
        }),
        temp.path(),
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap());

    // Verify status via read_task
    let res = call_tool(
        "read_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01"
        }),
        temp.path(),
    )
    .await;
    let text = res["content"][0]["text"].as_str().unwrap();
    let task: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(task["status"], "READY");
}

#[tokio::test]
async fn test_transition_proposed_to_stuck_governor() {
    let temp = tempdir().unwrap();
    setup_task(&temp, "PROPOSED");

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "PROPOSED",
            "to_status": "STUCK",
            "role": "GOVERNOR"
        }),
        temp.path(),
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap());

    // Verify status via read_task
    let res = call_tool(
        "read_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01"
        }),
        temp.path(),
    )
    .await;
    let text = res["content"][0]["text"].as_str().unwrap();
    let task: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(task["status"], "STUCK");
}

#[tokio::test]
async fn test_transition_stuck_to_dead_letter_governor() {
    let temp = tempdir().unwrap();
    setup_task(&temp, "STUCK");

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "STUCK",
            "to_status": "DEAD-LETTER",
            "role": "GOVERNOR"
        }),
        temp.path(),
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_transition_dead_letter_to_deprecated_governor() {
    let temp = tempdir().unwrap();
    setup_task_pulse(
        temp.path(),
        "S0001-B001-T01",
        forge_core::registry::TaskStatus::DeadLetter,
    );

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "DEAD-LETTER",
            "to_status": "DEPRECATED",
            "role": "GOVERNOR"
        }),
        temp.path(),
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_transition_pending_to_ready_dependency_fails() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let task_dir = root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&task_dir).unwrap();

    // T02 depends on T01
    let t01 = json!({
        "id": "T01",
        "blueprint": "B001",
        "specification": "S0001",
        "title": "T01",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": []
    });
    let t02 = json!({
        "id": "T02",
        "blueprint": "B001",
        "specification": "S0001",
        "title": "T02",
        "depends_on": ["T01"],
        "blocks": [],
        "ears_requirements": []
    });
    fs::write(task_dir.join("T01.json"), t01.to_string()).unwrap();
    fs::write(task_dir.join("T02.json"), t02.to_string()).unwrap();

    // Initial pulse for T01: READY (not COMPLETED)
    setup_task_pulse(
        root,
        "S0001-B001-T01",
        forge_core::registry::TaskStatus::Ready,
    );
    // Initial pulse for T02: PENDING
    setup_task_pulse(
        root,
        "S0001-B001-T02",
        forge_core::registry::TaskStatus::Pending,
    );

    // Attempt T02 PENDING -> READY
    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T02",
            "from_status": "PENDING",
            "to_status": "READY",
            "role": "GOVERNOR"
        }),
        root,
    )
    .await;

    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("INVALID_TRANSITION")
    );
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Dependency T01 is not COMPLETED")
    );
}

#[tokio::test]
async fn test_transition_pending_to_ready_dependency_success() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let task_dir = root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&task_dir).unwrap();

    // T02 depends on T01
    let t01 = json!({
        "id": "T01",
        "blueprint": "B001",
        "specification": "S0001",
        "title": "T01",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": []
    });
    let t02 = json!({
        "id": "T02",
        "blueprint": "B001",
        "specification": "S0001",
        "title": "T02",
        "depends_on": ["T01"],
        "blocks": [],
        "ears_requirements": []
    });
    fs::write(task_dir.join("T01.json"), t01.to_string()).unwrap();
    fs::write(task_dir.join("T02.json"), t02.to_string()).unwrap();

    // Initial pulse for T01: COMPLETED
    setup_task_pulse(
        root,
        "S0001-B001-T01",
        forge_core::registry::TaskStatus::Completed,
    );
    // Initial pulse for T02: PENDING
    setup_task_pulse(
        root,
        "S0001-B001-T02",
        forge_core::registry::TaskStatus::Pending,
    );

    // Attempt T02 PENDING -> READY
    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T02",
            "from_status": "PENDING",
            "to_status": "READY",
            "role": "GOVERNOR"
        }),
        root,
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);
}

#[tokio::test]
async fn test_transition_stuck_to_ready_governor() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    setup_task_pulse(
        root,
        "S0001-B001-T01",
        forge_core::registry::TaskStatus::Stuck,
    );

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "STUCK",
            "to_status": "READY",
            "role": "GOVERNOR"
        }),
        root,
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);
}

#[tokio::test]
async fn test_transition_approved_to_completed_governor() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    setup_task_pulse(
        root,
        "S0001-B001-T01",
        forge_core::registry::TaskStatus::Approved,
    );

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "APPROVED",
            "to_status": "COMPLETED",
            "role": "GOVERNOR"
        }),
        root,
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);
}

#[tokio::test]
async fn test_transition_approved_to_completed_no_role_fails() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    setup_task_pulse(
        root,
        "S0001-B001-T01",
        forge_core::registry::TaskStatus::Approved,
    );

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "APPROVED",
            "to_status": "COMPLETED"
        }),
        root,
    )
    .await;

    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("INVALID_TRANSITION")
    );
}

fn setup_task_pulse(
    root: &std::path::Path,
    global_id: &str,
    status: forge_core::registry::TaskStatus,
) {
    let parts: Vec<&str> = global_id.split('-').collect();
    if parts.len() >= 3 {
        let task_dir = root.join(format!(
            "forge/registry/specifications/{}/blueprints/{}/tasks",
            parts[0], parts[1]
        ));
        fs::create_dir_all(&task_dir).unwrap();
        let task_path = task_dir.join(format!("{}.json", parts[2]));
        if !task_path.exists() {
            let task = json!({
                "id": parts[2],
                "blueprint": parts[1],
                "specification": parts[0],
                "title": parts[2],
                "depends_on": [],
                "blocks": [],
                "ears_requirements": []
            });
            fs::write(task_path, task.to_string()).unwrap();
        }
    }

    let pulse_dir = root.join("forge/.runtime/tasks").join(global_id);
    fs::create_dir_all(&pulse_dir).unwrap();
    let extra = BTreeMap::new();

    let pulse = forge_core::registry::TaskPulse {
        context: Some(forge_core::registry::PulseContext {
            status: Some(status),
            extra,
            ..Default::default()
        }),
        ..Default::default()
    };
    fs::write(
        pulse_dir.join("pulse.json"),
        serde_json::to_string(&pulse).unwrap(),
    )
    .unwrap();
}

#[tokio::test]
async fn test_read_manifest_computed_statuses() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let spec_id = "S1";
    let bp_id = "B1";
    let task_id = "T1";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    // 1. Setup task file with status COMPLETED
    let task_dir = root
        .join("forge/registry/specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id)
        .join("tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let task_path = task_dir.join(format!("{}.json", task_id));
    let task_json = serde_json::json!({
        "id": task_id,
        "title": "T1",
        "blueprint": bp_id,
        "specification": spec_id,
        "depends_on": [],
        "blocks": [],
        "ears_requirements": []
    });
    fs::write(&task_path, serde_json::to_string(&task_json).unwrap()).unwrap();

    // 2. Setup pulse file with status COMPLETED
    let pulse_dir = root.join("forge/.runtime/tasks").join(&global_id);
    fs::create_dir_all(&pulse_dir).unwrap();
    let pulse_path = pulse_dir.join("pulse.json");
    let pulse_json = serde_json::json!({
        "context": {
            "status": "COMPLETED"
        }
    });
    fs::write(&pulse_path, serde_json::to_string(&pulse_json).unwrap()).unwrap();

    // 3. Setup manifest
    let manifest_path = root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    let manifest_json = serde_json::json!({
        "project": "Test",
        "version": "0.1.0",
        "specifications": [
            {
                "id": spec_id,
                "title": "S1",
                "blueprints": [
                    {
                        "id": bp_id,
                        "title": "B1",
                        "tasks": [
                            { "id": task_id, "title": "T1" }
                        ]
                    }
                ]
            }
        ]
    });
    fs::write(
        &manifest_path,
        serde_json::to_string(&manifest_json).unwrap(),
    )
    .unwrap();

    // 4. Call read_manifest
    let res = call_tool("read_manifest", &serde_json::json!({}), root).await;
    assert!(!res["isError"].as_bool().unwrap());

    let content_str = res["content"][0]["text"].as_str().unwrap();
    let manifest_val: serde_json::Value = serde_json::from_str(content_str).unwrap();

    // 5. Verify computed statuses are present in the JSON response
    let spec = &manifest_val["specifications"][0];
    assert_eq!(spec["effective_status"], "VERIFIED");

    let bp = &spec["blueprints"][0];
    assert_eq!(bp["effective_status"], "VERIFIED");

    let task_entry = &bp["tasks"][0];
    assert_eq!(task_entry["status"], "COMPLETED");
}

#[tokio::test]
async fn test_read_manifest_reports_pulse_authority() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let spec_id = "S0012";
    let bp_id = "B001";
    let task_id = "T11";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    // 1. Setup manifest with READY status
    let manifest_path = root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    let manifest_json = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [
            {
                "id": spec_id,
                "title": "S12",
                "blueprints": [
                    {
                        "id": bp_id,
                        "title": "B1",
                        "tasks": [
                            { "id": task_id, "title": "T11", "status": "READY" }
                        ]
                    }
                ]
            }
        ]
    });
    fs::write(
        &manifest_path,
        serde_json::to_string(&manifest_json).unwrap(),
    )
    .unwrap();

    // 2. Setup pulse with IN_PROGRESS status (Pulse Authority)
    let pulse_dir = root.join("forge/.runtime/tasks").join(&global_id);
    fs::create_dir_all(&pulse_dir).unwrap();
    let pulse_json = serde_json::json!({
        "context": {
            "status": "IN_PROGRESS"
        }
    });
    fs::write(
        pulse_dir.join("pulse.json"),
        serde_json::to_string(&pulse_json).unwrap(),
    )
    .unwrap();

    // 3. Call read_manifest
    let res = call_tool("read_manifest", &serde_json::json!({}), root).await;
    assert!(!res["isError"].as_bool().unwrap());
    let manifest_val: serde_json::Value =
        serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).unwrap();

    // 4. Verify Pulse status wins
    let task_entry = &manifest_val["specifications"][0]["blueprints"][0]["tasks"][0];
    assert_eq!(task_entry["status"], "IN_PROGRESS");

    // Blueprint should be in IMPLEMENTATION because of IN_PROGRESS task
    let bp = &manifest_val["specifications"][0]["blueprints"][0];
    assert_eq!(bp["effective_status"], "IMPLEMENTATION");
}

#[tokio::test]
async fn test_transition_inprogress_to_stuck_governor() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    setup_task_pulse(
        root,
        "S0001-B001-T01",
        forge_core::registry::TaskStatus::InProgress,
    );

    let res = call_tool(
        "transition_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "from_status": "IN_PROGRESS",
            "to_status": "STUCK",
            "role": "GOVERNOR"
        }),
        root,
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);

    // Verify status via read_task
    let read_res = call_tool(
        "read_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01"
        }),
        root,
    )
    .await;
    let text = read_res["content"][0]["text"].as_str().unwrap();
    let task: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(task["status"], "STUCK");
}

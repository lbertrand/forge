use crate::tools::registry::call_tool;
use forge_core::registry::{Manifest, SpecificationEntry, Task};
use serde_json::json;
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_read_manifest() {
    let temp = tempdir().unwrap();
    let manifest_path = temp.path().join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    let manifest = Manifest {
        project: "Test".to_string(),
        version: "0.1.0".to_string(),
        ..Default::default()
    };
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let res = call_tool("read_manifest", &json!({}), temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(res["content"][0]["text"].as_str().unwrap().contains("Test"));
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
            status: None,
            blueprints: vec![],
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
    let task_dir = temp
        .path()
        .join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    std::fs::create_dir_all(&task_dir).unwrap();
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

    std::fs::write(task_dir.join("T01.json"), task.to_string()).unwrap();

    let res = call_tool(
        "read_task",
        &json!({ "specification_id": "S0001", "blueprint_id": "B001", "task_id": "T01" }),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(res["content"][0]["text"].as_str().unwrap().contains("T01"));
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
    let mut updated_task = task.clone();
    updated_task.title = "Updated JSON".to_string();
    let res = call_tool(
        "write_task",
        &json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01",
            "task": updated_task
        }),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());

    // Verify it's still JSON and updated
    assert!(task_json_path.exists());
    let content = fs::read_to_string(&task_json_path).unwrap();
    assert!(content.contains("Updated JSON"));
}

#[tokio::test]
async fn test_invalid_json_formats() {
    let temp = tempdir().unwrap();

    // Invalid manifest
    let res = call_tool(
        "write_manifest",
        &json!({"manifest": {"invalid": "format"}}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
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
async fn test_write_manifest_fail() {
    let temp = tempdir().unwrap();
    // Valid format but filesystem error (directory doesn't exist and we didn't create it)
    let manifest = Manifest::default();
    let res = call_tool(
        "write_manifest",
        &json!({"manifest": manifest}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Error writing manifest")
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

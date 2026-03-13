use crate::tools::registry::call_tool;
use forge_core::registry::Manifest;
use serde_json::json;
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

    let res = call_tool(
        "read_manifest",
        &json!({"path": "forge/registry/manifest.json"}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(res["content"][0]["text"].as_str().unwrap().contains("Test"));
}

#[tokio::test]
async fn test_write_manifest() {
    let temp = tempdir().unwrap();
    let manifest_path = temp.path().join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    let manifest = Manifest {
        project: "Test".to_string(),
        version: "0.1.0".to_string(),
        ..Default::default()
    };

    let res = call_tool(
        "write_manifest",
        &json!({"manifest": manifest}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(manifest_path.exists());
}

#[tokio::test]
async fn test_read_blueprint_routing() {
    let temp = tempdir().unwrap();
    let bp_path = temp.path().join("blueprint.json");
    let bp = json!({"id": "B1", "title": "T", "specification": "S"});
    std::fs::write(&bp_path, bp.to_string()).unwrap();

    let res = call_tool(
        "read_blueprint",
        &json!({"path": "blueprint.json"}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_write_blueprint() {
    let temp = tempdir().unwrap();
    let bp_path = temp.path().join("blueprint.json");
    let bp = json!({"id": "B1", "title": "T", "specification": "S"});

    let res = call_tool(
        "write_blueprint",
        &json!({"path": "blueprint.json", "blueprint": bp}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(bp_path.exists());
}

#[tokio::test]
async fn test_read_task() {
    let temp = tempdir().unwrap();
    let task_path = temp.path().join("task.json");
    let task = json!({
        "id": "T1",
        "blueprint": "B1",
        "title": "Test",
        "status": "READY",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": []
    });
    std::fs::write(&task_path, task.to_string()).unwrap();

    let res = call_tool("read_task", &json!({"path": "task.json"}), temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(res["content"][0]["text"].as_str().unwrap().contains("T1"));
}

#[tokio::test]
async fn test_write_task() {
    let temp = tempdir().unwrap();
    let task_path = temp.path().join("task.json");
    let task = json!({
        "id": "T1",
        "blueprint": "B1",
        "title": "Test",
        "status": "READY",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": []
    });

    let res = call_tool(
        "write_task",
        &json!({"path": "task.json", "task": task}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(task_path.exists());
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

    // Invalid blueprint
    let res = call_tool(
        "write_blueprint",
        &json!({"path": "b.json", "blueprint": {"invalid": "format"}}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());

    // Invalid task
    let res = call_tool(
        "write_task",
        &json!({"path": "t.json", "task": {"invalid": "format"}}),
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
async fn test_registry_file_read_errors() {
    let temp = tempdir().unwrap();

    // Read manifest error
    let res = call_tool(
        "read_manifest",
        &json!({"path": "nonexistent.json"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());

    // Read blueprint error
    let res = call_tool(
        "read_blueprint",
        &json!({"path": "nonexistent.json"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());

    // Read task error
    let res = call_tool(
        "read_task",
        &json!({"path": "nonexistent.json"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_registry_file_write_errors() {
    let temp = tempdir().unwrap();

    // Write manifest error (invalid path)
    let manifest = Manifest::default();
    let res = call_tool(
        "write_manifest",
        &json!({"path": "/invalid/path/manifest.json", "manifest": manifest}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());

    // Write blueprint error (invalid path)
    let blueprint = json!({"id": "B1", "title": "T", "specification": "S", "tasks": []});
    let res = call_tool(
        "write_blueprint",
        &json!({"path": "/invalid/path/b.json", "blueprint": blueprint}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());

    // Write task error (invalid path)
    let task = json!({
        "id": "T1",
        "blueprint": "B1",
        "title": "Test",
        "status": "READY",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": []
    });
    let res = call_tool(
        "write_task",
        &json!({"path": "/invalid/path/t.json", "task": task}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
}

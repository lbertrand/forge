use crate::tools::registry::call_tool;
use forge_core::registry::{Blueprint, Manifest, Task};
use serde_json::json;
use std::fs;
use tempfile::tempdir;

fn assert_registry_exists(root: &std::path::Path, path: &str) {
    let p = root.join(path);
    let toon = p.with_extension("toon");
    let json = p.with_extension("json");
    assert!(
        toon.exists() || json.exists(),
        "Neither {:?} nor {:?} exists",
        toon,
        json
    );
}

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
        &json!({ "path": "forge/registry/manifest.json" }),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(res["content"][0]["text"].as_str().unwrap().contains("Test"));
}

#[tokio::test]
async fn test_read_manifest_toon() {
    let temp = tempdir().unwrap();
    let manifest_path = temp.path().join("forge/registry/manifest.toon");
    std::fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    let manifest = Manifest {
        project: "Test TOON".to_string(),
        version: "0.1.0".to_string(),
        ..Default::default()
    };
    let toon_content = toon_format::encode_default(&manifest).unwrap();
    std::fs::write(&manifest_path, toon_content).unwrap();

    let res = call_tool(
        "read_manifest",
        &json!({ "path": "forge/registry/manifest.json" }),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Test TOON")
    );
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
        &json!({ "manifest": manifest }),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert_registry_exists(temp.path(), "forge/registry/manifest");
}

#[tokio::test]
async fn test_read_blueprint_routing() {
    let temp = tempdir().unwrap();
    let bp_path = temp.path().join("blueprint.json");
    let bp = json!({"id": "B1", "title": "T", "specification": "S"});
    std::fs::write(&bp_path, bp.to_string()).unwrap();

    let res = call_tool(
        "read_blueprint",
        &json!({ "path": "blueprint.json" }),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_read_blueprint_toon() {
    let temp = tempdir().unwrap();
    let bp_path = temp.path().join("blueprint.toon");
    let bp = Blueprint {
        id: "B1".to_string(),
        title: "Test BP TOON".to_string(),
        specification: "S1".to_string(),
        ..Default::default()
    };
    let toon_content = toon_format::encode_default(&bp).unwrap();
    std::fs::write(&bp_path, toon_content).unwrap();

    let res = call_tool(
        "read_blueprint",
        &json!({ "path": "blueprint.json" }),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Test BP TOON")
    );
}

#[tokio::test]
async fn test_write_blueprint() {
    let temp = tempdir().unwrap();
    let _bp_path = temp.path().join("blueprint.json");
    let bp = json!({"id": "B1", "title": "T", "specification": "S"});

    let res = call_tool(
        "write_blueprint",
        &json!({"path": "blueprint.json", "blueprint": bp}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert_registry_exists(temp.path(), "blueprint");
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

    let res = call_tool("read_task", &json!({ "path": "task.json" }), temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(res["content"][0]["text"].as_str().unwrap().contains("T1"));
}

#[tokio::test]
async fn test_read_task_toon() {
    let temp = tempdir().unwrap();
    let task_path = temp.path().join("task.toon");
    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        title: "Test Task TOON".to_string(),
        ..Default::default()
    };
    let toon_content = toon_format::encode_default(&task).unwrap();
    std::fs::write(&task_path, toon_content).unwrap();

    let res = call_tool("read_task", &json!({ "path": "task.json" }), temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);
    let text = res["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("T1"));
    assert!(text.contains("Test Task TOON"));
}

#[tokio::test]
async fn test_write_task() {
    let temp = tempdir().unwrap();
    let _task_path = temp.path().join("task.json");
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
    assert_registry_exists(temp.path(), "task");
}

#[tokio::test]
async fn test_write_task_preserves_format() {
    let temp = tempdir().unwrap();
    let task_dir = temp.path().join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&task_dir).unwrap();

    // 1. Create a JSON task
    let task_json_path = task_dir.join("T1.json");
    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        title: "Initial JSON".to_string(),
        ..Default::default()
    };
    fs::write(&task_json_path, serde_json::to_string(&task).unwrap()).unwrap();

    // 2. Write update via tool
    let mut updated_task = task.clone();
    updated_task.title = "Updated JSON".to_string();
    let res = call_tool(
        "write_task",
        &json!({"path": "forge/registry/blueprints/B1/tasks/T1.json", "task": updated_task}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());

    // Verify it's still JSON and updated
    assert!(task_json_path.exists());
    assert!(!task_dir.join("T1.toon").exists());
    let content = fs::read_to_string(&task_json_path).unwrap();
    assert!(content.contains("Updated JSON"));

    // 3. Create a TOON task
    let task_toon_path = task_dir.join("T2.toon");
    let task2 = Task {
        id: "T2".to_string(),
        blueprint: "B1".to_string(),
        title: "Initial TOON".to_string(),
        ..Default::default()
    };
    let toon_content = toon_format::encode_default(&task2).unwrap();
    fs::write(&task_toon_path, toon_content).unwrap();

    // 4. Write update via tool
    let mut updated_task2 = task2.clone();
    updated_task2.title = "Updated TOON".to_string();
    let res = call_tool(
        "write_task",
        &json!({"path": "forge/registry/blueprints/B1/tasks/T2.json", "task": updated_task2}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());

    // Verify it's still TOON and updated
    assert!(task_toon_path.exists());
    assert!(!task_dir.join("T2.json").exists());
    let content = fs::read_to_string(&task_toon_path).unwrap();
    assert!(content.contains("Updated TOON"));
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
        &json!({ "path": "nonexistent.json" }),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());

    // Read blueprint error
    let res = call_tool(
        "read_blueprint",
        &json!({ "path": "nonexistent.json" }),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());

    // Read task error
    let res = call_tool(
        "read_task",
        &json!({ "path": "nonexistent.json" }),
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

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
    // Create a file where the directory should be to trigger an IO error
    std::fs::create_dir_all(temp.path().join("forge")).unwrap();
    std::fs::write(temp.path().join("forge/registry"), "").unwrap();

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

    let res = call_tool(
        "write_task",
        &json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "task": task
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
async fn test_write_manifest_success() {
    let temp = tempdir().unwrap();
    let manifest = Manifest {
        project: "Test".to_string(),
        ..Default::default()
    };
    let res = call_tool(
        "write_manifest",
        &json!({"manifest": manifest}),
        temp.path(),
    )
    .await;
    if res["isError"].as_bool().unwrap() {
        println!("Error output: {}", res["content"][0]["text"]);
    }
    assert!(!res["isError"].as_bool().unwrap());
    assert!(temp.path().join("forge/registry/manifest.json").exists());
}

#[tokio::test]
async fn test_patch_tools_success() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    // 1. patch_manifest
    let manifest_path = root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    fs::write(&manifest_path, r#"{"project":"Initial","version":"0.1.0","config":{"gates":{},"modularity":{"max_file_lines":500}},"specifications":[]}"#).unwrap();

    let res = call_tool(
        "patch_manifest",
        &json!({"patch": {"project": "Updated"}}),
        root,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());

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
async fn test_patch_pulse_and_crisis_success() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    // 1. patch_pulse
    let pulse_dir = root.join("forge/.runtime/pulses");
    fs::create_dir_all(&pulse_dir).unwrap();
    let pulse_path = pulse_dir.join("S1-B1-T1.json");
    fs::write(&pulse_path, r#"{"context":{"current_phase":"TEST","completed_steps":[],"planned_steps":[],"failure_count":0}}"#).unwrap();

    let res = call_tool(
        "patch_pulse",
        &json!({
            "global_id": "S1-B1-T1",
            "patch": {"context": {"current_phase": "UPDATED"}}
        }),
        root,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());

    // 2. patch_crisis
    let crisis_path = pulse_dir.join("S1-B1-T1-crisis.json");
    fs::write(&crisis_path, r#"{"global_id":"S1-B1-T1","status":"READY","failure_count":0,"title":"T","dependency_analysis":{"depends_on":[],"blocks":[]},"error_history":[]}"#).unwrap();

    let res = call_tool(
        "patch_crisis",
        &json!({
            "global_id": "S1-B1-T1",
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
        ("patch_pulse", json!({})),
        ("patch_pulse", json!({"global_id": "G1"})),
        ("patch_crisis", json!({})),
        ("patch_crisis", json!({"global_id": "G1"})),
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

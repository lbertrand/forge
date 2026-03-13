use crate::tools::registry::call_tool;
use forge_core::registry::{Manifest, Task, TaskStatus};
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

    let res = call_tool("read_manifest", &json!({"path": "forge/registry/manifest.json"}), temp.path()).await;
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

    let res = call_tool("write_manifest", &json!({"manifest": manifest}), temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(manifest_path.exists());
}

#[tokio::test]
async fn test_read_blueprint_routing() {
    let temp = tempdir().unwrap();
    let bp_path = temp.path().join("blueprint.json");
    let bp = json!({"id": "B1", "title": "T", "specification": "S"});
    std::fs::write(&bp_path, bp.to_string()).unwrap();

    let res = call_tool("read_blueprint", &json!({"path": "blueprint.json"}), temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());
}

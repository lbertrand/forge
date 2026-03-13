use crate::tools::system::call_tool;
use forge_core::registry::Manifest;
use serde_json::json;
use tempfile::tempdir;

#[tokio::test]
async fn test_facility_set_phase() {
    let temp = tempdir().unwrap();
    let manifest_path = temp.path().join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    let manifest = Manifest {
        project: "Test".to_string(),
        version: "0.1.0".to_string(),
        ..Default::default()
    };
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let res = call_tool("facility_set_phase", &json!({"phase": "PLANNING"}), temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());
    
    let updated: Manifest = serde_json::from_str(&std::fs::read_to_string(manifest_path).unwrap()).unwrap();
    assert_eq!(format!("{:?}", updated.status).to_uppercase(), "PLANNING");
}

#[tokio::test]
async fn test_facility_sync_routing() {
    let temp = tempdir().unwrap();
    // Setup minimal forge env for sync
    std::fs::create_dir_all(temp.path().join("forge/registry")).unwrap();
    std::fs::write(temp.path().join("forge/registry/manifest.json"), r#"{"project":"T","version":"1","specifications":[]}"#).unwrap();

    let res = call_tool("facility_sync", &json!({}), temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(res["content"][0]["text"].as_str().unwrap().contains("Facility synchronization complete"));
}

#[tokio::test]
async fn test_check_module_health_not_found() {
    let temp = tempdir().unwrap();
    let res = call_tool("check_module_health", &json!({"path": "missing.rs"}), temp.path()).await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(res["content"][0]["text"].as_str().unwrap().contains("File not found"));
}

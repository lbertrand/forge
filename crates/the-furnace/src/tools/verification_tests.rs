use crate::tools::verification::call_tool;
use serde_json::json;
use tempfile::tempdir;

#[tokio::test]
async fn test_ears_validate() {
    let temp = tempdir().unwrap();
    let res = call_tool("ears_validate", &json!({"text": "Ubiquitous: The system shall work."}), temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_coverage_check_invalid() {
    let temp = tempdir().unwrap();
    let res = call_tool("coverage_check", &json!({"path": "missing.lcov"}), temp.path()).await;
    // Coverage validator returns a result string even on error in some cases, let's verify routing
    assert!(res["content"][0]["text"].as_str().unwrap().contains("Coverage report error"));
}

use crate::tools::verification::call_tool;
use serde_json::json;
use tempfile::tempdir;

#[tokio::test]
async fn test_ears_validate() {
    let temp = tempdir().unwrap();
    let res = call_tool(
        "ears_validate",
        &json!({"text": "Ubiquitous: The system shall work."}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_coverage_check_invalid() {
    let temp = tempdir().unwrap();
    let res = call_tool(
        "coverage_check",
        &json!({"path": "missing.lcov"}),
        temp.path(),
    )
    .await;
    // Coverage validator returns a result string even on error in some cases, let's verify routing
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Coverage report error")
    );
}

#[tokio::test]
async fn test_mutation_check_invalid() {
    let temp = tempdir().unwrap();
    let res = call_tool(
        "mutation_check",
        &json!({"path": "missing.json"}),
        temp.path(),
    )
    .await;
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Mutation report error")
    );
}

#[tokio::test]
async fn test_purity_check_routing() {
    let temp = tempdir().unwrap();
    let res = call_tool("purity_check", &json!({}), temp.path()).await;
    // Purity check may succeed or fail depending on the temp dir content (likely succeed if empty)
    assert!(res["content"][0]["text"].as_str().is_some());
}

#[tokio::test]
async fn test_verification_unknown_tool() {
    let temp = tempdir().unwrap();
    let res = call_tool("unknown_tool", &json!({}), temp.path()).await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Unknown verification tool")
    );
}

use crate::tools::verification::call_tool;
use serde_json::json;
use tempfile::tempdir;

#[tokio::test]
async fn test_ears_validate() {
    let temp = tempdir().unwrap();
    let res = call_tool(
        "verify_ears",
        &json!({"text": "Ubiquitous: The system shall work."}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_ears_validate_error() {
    let temp = tempdir().unwrap();
    let res = call_tool("verify_ears", &json!({"text": "Invalid"}), temp.path()).await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("EARS syntax error")
    );
}

#[tokio::test]
async fn test_bdd_validate() {
    let temp = tempdir().unwrap();

    // 1. Success
    let res = call_tool(
        "verify_bdd",
        &json!({"text": "GIVEN a WHEN b THEN c"}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());

    // 2. Error
    let res = call_tool(
        "verify_bdd",
        &json!({"text": "GIVEN a THEN c"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_modularity_check_routing() {
    let temp = tempdir().unwrap();
    let file_path = temp.path().join("test.rs");
    std::fs::write(&file_path, "fn test() {}").unwrap();

    let res = call_tool(
        "verify_modularity",
        &json!({"path": "test.rs"}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_coverage_check_invalid() {
    let temp = tempdir().unwrap();
    let res = call_tool(
        "verify_coverage",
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
        "verify_mutation",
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
    let res = call_tool("verify_purity", &json!({}), temp.path()).await;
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

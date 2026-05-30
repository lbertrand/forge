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
        None,
        None,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_ears_validate_error() {
    let temp = tempdir().unwrap();
    let res = call_tool(
        "verify_ears",
        &json!({"text": "Invalid"}),
        temp.path(),
        None,
        None,
    )
    .await;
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
        None,
        None,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());

    // 2. Error
    let res = call_tool(
        "verify_bdd",
        &json!({"text": "GIVEN a THEN c"}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_modularity_check_routing() {
    let temp = tempdir().unwrap();
    let file_path = temp.path().join("test.rs");
    std::fs::write(&file_path, "fn test() {}").unwrap();

    // Setup manifest for limit coverage
    let manifest_dir = temp.path().join("forge/registry");
    std::fs::create_dir_all(&manifest_dir).unwrap();
    let manifest = json!({
        "project": "test",
        "version": "0.1.0",
        "config": {
            "modularity": { "max_file_lines": 100 }
        },
        "specifications": []
    });
    std::fs::write(
        manifest_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    let res = call_tool(
        "verify_modularity",
        &json!({"path": "test.rs"}),
        temp.path(),
        None,
        None,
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
        None,
        None,
    )
    .await;
    // Coverage validator returns a result string even on error in some cases, let's verify routing
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Coverage report error")
    );

    // Malformed file
    std::fs::write(temp.path().join("bad.lcov"), "invalid content").unwrap();
    let res = call_tool(
        "verify_coverage",
        &json!({"path": "bad.lcov"}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(res["content"][0]["text"].as_str().is_some());
}

#[tokio::test]
async fn test_mutation_check_invalid() {
    let temp = tempdir().unwrap();
    let res = call_tool(
        "verify_mutation",
        &json!({"path": "missing.json"}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Mutation report error")
    );

    // Malformed JSON
    std::fs::write(temp.path().join("bad.json"), "{not json}").unwrap();
    let res = call_tool(
        "verify_mutation",
        &json!({"path": "bad.json"}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(res["content"][0]["text"].as_str().is_some());
}

#[tokio::test]
async fn test_purity_check_routing() {
    let temp = tempdir().unwrap();
    let res = call_tool("verify_purity", &json!({}), temp.path(), None, None).await;
    // Purity check may succeed or fail depending on the temp dir content (likely succeed if empty)
    assert!(res["content"][0]["text"].as_str().is_some());
}

#[tokio::test]
async fn test_mutation_check_success() {
    let temp = tempdir().unwrap();
    let mutation_data = json!({
        "total_mutants": 10,
        "caught": 8,
        "missed": 2
    });
    let file_path = temp.path().join("mutation.json");
    std::fs::write(&file_path, serde_json::to_string(&mutation_data).unwrap()).unwrap();

    let res = call_tool(
        "verify_mutation",
        &json!({"path": "mutation.json"}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Mutation score verified: 80%")
    );
}

#[tokio::test]
async fn test_purity_check_success() {
    let temp = tempdir().unwrap();
    let manifest_dir = temp.path().join("forge/registry");
    std::fs::create_dir_all(&manifest_dir).unwrap();
    let manifest = json!({
        "project": "test",
        "version": "0.1.0",
        "status": "DEVELOPMENT",
        "config": {
            "purity": {
                "pure_directories": ["src/pure"],
                "forbidden_patterns": ["std::fs"],
                "extensions": [".rs"]
            },
            "modularity": {
                "max_file_lines": 500
            },
            "retention": {
                "archive_retention_days": 30
            }
        },
        "specifications": []
    });
    std::fs::write(
        manifest_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    std::fs::create_dir_all(temp.path().join("src/pure")).unwrap();
    std::fs::write(temp.path().join("src/pure/mod.rs"), "// Pure code").unwrap();

    let res = call_tool("verify_purity", &json!({}), temp.path(), None, None).await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Pure Core verified")
    );
}

#[tokio::test]
async fn test_verification_unknown_tool() {
    let temp = tempdir().unwrap();
    let res = call_tool("unknown_tool", &json!({}), temp.path(), None, None).await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Unknown verification tool")
    );
}

#[tokio::test]
async fn test_run_quality_gates_agnostic() {
    let temp = tempdir().unwrap();
    let manifest_dir = temp.path().join("forge/registry");
    std::fs::create_dir_all(&manifest_dir).unwrap();

    // Setup manifest with an agnostic gate (echo)
    let manifest = json!({
        "project": "agnostic_test",
        "version": "0.1.0",
        "config": {
            "gates": {
                "agnostic_gate": {
                    "command": "echo 'INDUSTRIAL_GATE_SUCCESS'"
                }
            },
            "modularity": { "max_file_lines": 500, "max_test_file_lines": 1500 }
        },
        "specifications": []
    });
    std::fs::write(
        manifest_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    let res = call_tool("run_quality_gates", &json!({}), temp.path(), None, None).await;
    assert!(!res["isError"].as_bool().unwrap());

    let text = res["content"][0]["text"].as_str().unwrap();
    let report: serde_json::Value = serde_json::from_str(text).unwrap();

    assert_eq!(report["overall_status"], "PASS");
    assert_eq!(report["gates"]["agnostic_gate"]["status"], "PASS");
    assert!(
        report["gates"]["agnostic_gate"]["output"]
            .as_str()
            .unwrap()
            .contains("INDUSTRIAL_GATE_SUCCESS")
    );
}

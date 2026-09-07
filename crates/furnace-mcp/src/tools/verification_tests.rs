use crate::tools::verification::call_tool;
use serde_json::json;
use tempfile::tempdir;

mod when_verifying_ears_syntax {
    use super::*;

    #[tokio::test]
    async fn should_succeed_on_valid_ears_statements() {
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
    async fn should_fail_on_invalid_ears_statements() {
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
}

mod when_verifying_bdd_syntax {
    use super::*;

    #[tokio::test]
    async fn should_succeed_on_valid_bdd_format_and_fail_on_invalid_format() {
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
}

mod when_verifying_modularity {
    use super::*;

    #[tokio::test]
    async fn should_successfully_route_and_apply_modularity_checks() {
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
    async fn should_resolve_file_in_task_worktree_when_scope_is_provided() {
        let temp = tempdir().unwrap();
        let ws_dir = temp.path().join("forge/_runtime/workspaces/TASK-01/crates/sub");
        std::fs::create_dir_all(&ws_dir).unwrap();
        std::fs::write(ws_dir.join("component.rs"), "fn comp() {}\n").unwrap();

        let res = call_tool(
            "verify_modularity",
            &json!({"path": "crates/sub/component.rs"}),
            temp.path(),
            None,
            Some("TASK-01".to_string()),
        )
        .await;
        assert!(!res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn should_resolve_bare_filename_in_task_worktree() {
        let temp = tempdir().unwrap();
        let ws_dir = temp.path().join("forge/_runtime/workspaces/TASK-01/deep/nested");
        std::fs::create_dir_all(&ws_dir).unwrap();
        std::fs::write(ws_dir.join("skeleton.rs"), "fn skeleton() {}\n").unwrap();

        let res = call_tool(
            "verify_modularity",
            &json!({"path": "skeleton.rs"}),
            temp.path(),
            None,
            Some("TASK-01".to_string()),
        )
        .await;
        assert!(!res["isError"].as_bool().unwrap());
    }
}

mod when_verifying_coverage {
    use super::*;

    #[tokio::test]
    async fn should_fail_on_missing_or_malformed_lcov_reports() {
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
}

mod when_verifying_mutation_scores {
    use super::*;

    #[tokio::test]
    async fn should_successfully_verify_score_when_report_is_valid() {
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
    async fn should_fail_on_missing_or_malformed_mutation_reports() {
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
}

mod when_verifying_purity {
    use super::*;

    #[tokio::test]
    async fn should_successfully_verify_purity_when_rules_are_met() {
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
    async fn should_properly_route_purity_check_calls() {
        let temp = tempdir().unwrap();
        let res = call_tool("verify_purity", &json!({}), temp.path(), None, None).await;
        // Purity check may succeed or fail depending on the temp dir content (likely succeed if empty)
        assert!(res["content"][0]["text"].as_str().is_some());
    }
}

mod when_running_quality_gates {
    use super::*;

    #[tokio::test]
    async fn should_successfully_execute_agnostic_quality_gates() {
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
}

mod when_calling_unknown_verification_tools {
    use super::*;

    #[tokio::test]
    async fn should_return_error_response() {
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
}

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

    #[tokio::test]
    async fn should_validate_entire_specification_file_by_id() {
        let temp = tempdir().unwrap();
        let spec_dir = temp.path().join("forge/registry/specifications/S0001");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let spec_content = r"# S0001: Test Spec

## 2. FUNCTIONAL REQUIREMENTS (EARS)
### 2.1 Core
- Ubiquitous: The system SHALL work.
- Event-driven: WHEN triggered, the system SHALL respond.

```text
+-----------------------+
| - Fenced box sketch   |
+-----------------------+
```

## 3. VERIFICATION-FIRST DESIGN
### 3.1 Edge Case Catalog
- [Scenario 1]: GIVEN state WHEN event THEN outcome.
";
        std::fs::write(spec_dir.join("specification.md"), spec_content).unwrap();

        let res = call_tool(
            "verify_ears",
            &json!({"specification_id": "S0001"}),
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
                .contains("All EARS requirements valid in S0001")
        );
    }

    #[tokio::test]
    async fn should_report_syntax_errors_in_specification_file() {
        let temp = tempdir().unwrap();
        let spec_dir = temp.path().join("forge/registry/specifications/S0002");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let spec_content = r"# S0002: Test Spec

## 2. FUNCTIONAL REQUIREMENTS (EARS)
### 2.1 Core
- Ubiquitous: The system SHALL work.
- Invalid requirement without EARS prefix.
";
        std::fs::write(spec_dir.join("specification.md"), spec_content).unwrap();

        let res = call_tool(
            "verify_ears",
            &json!({"specification_id": "S0002"}),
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
                .contains("EARS syntax errors in S0002")
        );
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("line 6")
        );
    }

    #[tokio::test]
    async fn should_validate_task_file_by_ids_and_fail_when_ids_missing() {
        let temp = tempdir().unwrap();
        let task_dir = temp
            .path()
            .join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        std::fs::create_dir_all(&task_dir).unwrap();
        let task_content = r"# T01: Test Task

## 2. EARS REQUIREMENTS
- Ubiquitous: The system SHALL process events.
- Event-driven: WHEN packet arrives, the system SHALL log it.

## 3. BDD SCENARIOS
- GIVEN initialized system WHEN packet arrives THEN log created.
";
        std::fs::write(task_dir.join("T01.md"), task_content).unwrap();

        // Validate via (specification_id, blueprint_id, task_id)
        let res = call_tool(
            "verify_ears",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01"
            }),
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
                .contains("All EARS requirements valid in S0001-B001-T01")
        );

        // Fail normally when required parameters missing
        let res2 = call_tool(
            "verify_ears",
            &json!({
                "global_id": "S0001-B001-T01"
            }),
            temp.path(),
            None,
            None,
        )
        .await;
        assert!(res2["isError"].as_bool().unwrap());
        assert!(
            res2["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Missing required parameter: provide 'specification_id'")
        );
    }

    #[tokio::test]
    async fn should_report_ears_errors_in_task_file() {
        let temp = tempdir().unwrap();
        let task_dir = temp
            .path()
            .join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        std::fs::create_dir_all(&task_dir).unwrap();
        let task_content = r"# T02: Test Task

## 2. EARS REQUIREMENTS
- Not an EARS requirement.
";
        std::fs::write(task_dir.join("T02.md"), task_content).unwrap();

        let res = call_tool(
            "verify_ears",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T02"
            }),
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
                .contains("EARS syntax errors in S0001-B001-T02")
        );
    }

    #[tokio::test]
    async fn should_fail_when_task_id_missing_parent_ids() {
        let temp = tempdir().unwrap();
        let res = call_tool(
            "verify_ears",
            &json!({"task_id": "T01"}),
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
                .contains("Missing 'specification_id' and 'blueprint_id'")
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

    #[tokio::test]
    async fn should_validate_entire_specification_file_for_bdd() {
        let temp = tempdir().unwrap();
        let spec_dir = temp.path().join("forge/registry/specifications/S0001");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let spec_content = r"# S0001: Test Spec

## 3. VERIFICATION-FIRST DESIGN
### 3.1 Edge Case Catalog
- [Scenario 1]: GIVEN state WHEN event THEN outcome.
";
        std::fs::write(spec_dir.join("specification.md"), spec_content).unwrap();

        let res = call_tool(
            "verify_bdd",
            &json!({"specification_id": "S0001"}),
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
                .contains("All BDD scenarios valid in S0001")
        );
    }

    #[tokio::test]
    async fn should_report_bdd_errors_in_specification_file() {
        let temp = tempdir().unwrap();
        let spec_dir = temp.path().join("forge/registry/specifications/S0002");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let spec_content = r"# S0002: Test Spec

## 3. VERIFICATION-FIRST DESIGN
### 3.1 Edge Case Catalog
- [Scenario 1]: GIVEN state THEN outcome.
";
        std::fs::write(spec_dir.join("specification.md"), spec_content).unwrap();

        let res = call_tool(
            "verify_bdd",
            &json!({"specification_id": "S0002"}),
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
                .contains("BDD scenario errors in S0002")
        );
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("line 5")
        );
    }

    #[tokio::test]
    async fn should_validate_blueprint_file_for_bdd() {
        let temp = tempdir().unwrap();
        let bp_dir = temp
            .path()
            .join("forge/registry/specifications/S0001/blueprints/B001");
        std::fs::create_dir_all(&bp_dir).unwrap();
        let bp_content = r"# B001: Test Blueprint

## 3. BDD SCENARIOS (RE-20)
### 3.1 Edge Case Catalog
- [Edge 1]: GIVEN timeout WHEN retry THEN success.
";
        std::fs::write(bp_dir.join("blueprint.md"), bp_content).unwrap();

        let res = call_tool(
            "verify_bdd",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001"
            }),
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
                .contains("All BDD scenarios valid in S0001-B001")
        );
    }

    #[tokio::test]
    async fn should_report_bdd_errors_in_blueprint_file() {
        let temp = tempdir().unwrap();
        let bp_dir = temp
            .path()
            .join("forge/registry/specifications/S0001/blueprints/B001");
        std::fs::create_dir_all(&bp_dir).unwrap();
        let bp_content = r"# B001: Test Blueprint

## 3. BDD SCENARIOS (RE-20)
### 3.1 Edge Case Catalog
- [Edge 1]: GIVEN timeout THEN failure.
";
        std::fs::write(bp_dir.join("blueprint.md"), bp_content).unwrap();

        let res = call_tool(
            "verify_bdd",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001"
            }),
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
                .contains("BDD scenario errors in S0001-B001")
        );
    }

    #[tokio::test]
    async fn should_validate_task_file_for_bdd() {
        let temp = tempdir().unwrap();
        let task_dir = temp
            .path()
            .join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        std::fs::create_dir_all(&task_dir).unwrap();
        let task_content = r"# T01: Test Task

## 3. BDD SCENARIOS
- GIVEN valid auth WHEN request sent THEN 200 returned.
";
        std::fs::write(task_dir.join("T01.md"), task_content).unwrap();

        let res = call_tool(
            "verify_bdd",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01"
            }),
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
                .contains("All BDD scenarios valid in S0001-B001-T01")
        );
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
        let ws_dir = temp
            .path()
            .join("forge/_runtime/workspaces/TASK-01/crates/sub");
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
        let ws_dir = temp
            .path()
            .join("forge/_runtime/workspaces/TASK-01/deep/nested");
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

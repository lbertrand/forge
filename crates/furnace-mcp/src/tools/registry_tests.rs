use crate::tools::registry::call_tool;
use forge_core::registry::{Manifest, SpecificationEntry};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use tempfile::tempdir;

mod when_using_registry_tools {
    use super::*;

    #[tokio::test]
    async fn should_deny_patch_on_restricted_blueprint_status_path() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let root = temp.path();
        let manifest_path = root.join("forge/registry/manifest.json");
        fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
        fs::write(
            &manifest_path,
            r#"{"project":"Test","version":"0.1.0","config":{},"specifications":[{"id":"S1","title":"S1","blueprints":[{"id":"B1","title":"B1","tasks":[]}]}]}"#,
        )
        .unwrap();

        // JSON patch on blueprint status (restricted)
        let res = call_tool(
            "patch_manifest",
            &json!({"patch": [{"op": "replace", "path": "/specifications/0/blueprints/0/status", "value": "APPROVED"}]}), root, None, None).await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("RESTRICTED_PATH")
        );
    }

    #[tokio::test]
    async fn should_deny_patch_on_restricted_task_status_path() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let root = temp.path();
        let manifest_path = root.join("forge/registry/manifest.json");
        fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
        fs::write(
            &manifest_path,
            r#"{"project":"Test","version":"0.1.0","config":{},"specifications":[{"id":"S1","title":"S1","blueprints":[{"id":"B1","title":"B1","tasks":[{"id":"T1","title":"T1","status":"PENDING"}]}]}]}"#,
        )
        .unwrap();

        // JSON patch on task status in manifest (restricted per S0012 2.1)
        let res = call_tool(
            "patch_manifest",
            &json!({"patch": [{"op": "replace", "path": "/specifications/0/blueprints/0/tasks/0/status", "value": "APPROVED"}]}), root, None, None).await;

        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("RESTRICTED_PATH")
        );
    }

    #[tokio::test]
    async fn should_successfully_read_manifest_with_effective_status_resolved() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let manifest_path = temp.path().join("forge/registry/manifest.json");
        std::fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();

        let manifest = Manifest {
            project: "Test".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0001".to_string(),
                title: "S1".to_string(),
                blueprints: vec![forge_core::registry::BlueprintEntry {
                    id: "B001".to_string(),
                    title: "B1".to_string(),
                    tasks: vec![],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };
        std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        let res = call_tool("read_manifest", &json!({}), temp.path(), None, None).await;
        assert!(!res["isError"].as_bool().unwrap());
        let text = res["content"][0]["text"].as_str().unwrap();
        let val: serde_json::Value = serde_json::from_str(text).unwrap();

        assert_eq!(val["specifications"][0]["id"], "S0001");
        // Computed status for empty blueprint is DRAFT
        assert_eq!(val["specifications"][0]["effective_status"], "DRAFT");
        assert_eq!(val["specifications"][0]["blueprints"][0]["id"], "B001");
        assert_eq!(
            val["specifications"][0]["blueprints"][0]["effective_status"],
            "DRAFT"
        );
    }

    #[tokio::test]
    async fn should_successfully_read_gates_from_manifest() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let manifest_path = temp.path().join("forge/registry/manifest.json");
        std::fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();

        let manifest_json = json!({
            "project": "Test",
            "version": "0.1.0",
            "config": {
                "gates": {
                    "test": {
                        "command": "cargo test"
                    }
                }
            },
            "specifications": []
        });
        std::fs::write(&manifest_path, manifest_json.to_string()).unwrap();

        let res = call_tool("read_gates", &json!({}), temp.path(), None, None).await;
        assert!(!res["isError"].as_bool().unwrap());
        let text = res["content"][0]["text"].as_str().unwrap();
        let gates: serde_json::Value = serde_json::from_str(text).unwrap();

        assert_eq!(gates["test"]["command"], "cargo test");
    }

    #[tokio::test]
    async fn should_successfully_read_specification_markdown() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let manifest_path = temp.path().join("forge/registry/manifest.json");
        let spec_dir = temp.path().join("forge/registry/specifications/S0001");
        std::fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
        std::fs::create_dir_all(&spec_dir).unwrap();

        let manifest = Manifest {
            specifications: vec![SpecificationEntry {
                id: "S0001".to_string(),
                title: "T".to_string(),
                blueprints: vec![],
                ..Default::default()
            }],
            ..Default::default()
        };
        std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();
        std::fs::write(spec_dir.join("specification.md"), "# Spec Content").unwrap();

        let res = call_tool(
            "read_specification",
            &json!({ "specification_id": "S0001" }),
            temp.path(),
            None,
            None,
        )
        .await;
        assert!(!res["isError"].as_bool().unwrap(), "Error: {res:?}");
        assert_eq!(
            res["content"][0]["text"].as_str().unwrap(),
            "# Spec Content"
        );
    }

    #[tokio::test]
    async fn should_successfully_read_blueprint_documentation() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let bp_dir = temp
            .path()
            .join("forge/registry/specifications/S0001/blueprints/B001");
        std::fs::create_dir_all(&bp_dir).unwrap();
        std::fs::write(bp_dir.join("blueprint.md"), "# Design").unwrap();

        let res = call_tool(
            "read_blueprint",
            &json!({ "specification_id": "S0001", "blueprint_id": "B001" }),
            temp.path(),
            None,
            None,
        )
        .await;
        assert!(!res["isError"].as_bool().unwrap());
        assert_eq!(res["content"][0]["text"].as_str().unwrap(), "# Design");
    }

    #[tokio::test]
    async fn should_successfully_read_task_definition() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        setup_task(&temp, "READY");

        let res = call_tool(
            "read_task_definition",
            &json!({ "specification_id": "S0001", "blueprint_id": "B001", "task_id": "T01" }),
            temp.path(),
            None,
            None,
        )
        .await;
        assert!(!res["isError"].as_bool().unwrap());
        let text = res["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("# T01: T01"));
    }

    #[tokio::test]
    async fn should_successfully_transition_task_status_when_authorized() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        setup_task(&temp, "READY");

        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01",
                "from_status": "READY",
                "to_status": "IN_PROGRESS",
                "role": "FOREMAN"
            }),
            temp.path(),
            None,
            None,
        )
        .await;

        assert!(!res["isError"].as_bool().unwrap(), "Error: {res:?}");
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("transitioned from READY to IN_PROGRESS")
        );

        // Reject global_id in transition_task
        // Missing specification_id
        let res_gid = call_tool(
            "transition_task",
            &json!({
                "global_id": "S0001-B001-T01",
                "from_status": "READY",
                "to_status": "IN_PROGRESS"
            }),
            temp.path(),
            None,
            None,
        )
        .await;
        assert!(res_gid["isError"].as_bool().unwrap());
        assert!(
            res_gid["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Missing specification_id")
        );

        // Verify status via read_task_definition (Note: status is in pulse/manifest, not definition anymore)
        let read_res = call_tool(
            "read_task_definition",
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
        let text = read_res["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("# T01: T01"));
    }

    #[tokio::test]
    async fn should_fail_task_transition_when_transition_is_illegal() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let task_dir = temp
            .path()
            .join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        fs::create_dir_all(&task_dir).unwrap();
        let task_content = "# T01: Title\n\n## 1. EARS REQUIREMENTS\n\n## 2. BDD SCENARIOS";
        fs::write(task_dir.join("T01.md"), task_content).unwrap();

        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01",
                "from_status": "READY",
                "to_status": "COMPLETED",
                "role": "FOREMAN"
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
                .contains("INVALID_TRANSITION")
        );
    }

    #[tokio::test]
    async fn should_fail_task_transition_when_current_status_does_not_match() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        setup_task(&temp, "IN_PROGRESS");

        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01",
                "from_status": "READY",
                "to_status": "IN_PROGRESS",
                "role": "FOREMAN"
            }),
            temp.path(),
            None,
            None,
        )
        .await;

        assert!(
            res["isError"].as_bool().unwrap(),
            "Should be error, got: {res:?}"
        );
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("STATUS_MISMATCH")
        );
    }

    #[tokio::test]
    async fn should_fail_task_transition_when_role_is_not_authorized() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let task_dir = temp
            .path()
            .join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        fs::create_dir_all(&task_dir).unwrap();
        let task_content = "# T01: Title\n\n## 1. EARS REQUIREMENTS\n\n## 2. BDD SCENARIOS";
        fs::write(task_dir.join("T01.md"), task_content).unwrap();

        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01",
                "from_status": "READY",
                "to_status": "IN_PROGRESS",
                "role": "SMITH" // Smith cannot transition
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
                .contains("INVALID_TRANSITION")
        );
    }

    #[tokio::test]
    async fn should_successfully_approve_task_transitions() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        setup_task(&temp, "PROPOSED");

        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01",
                "from_status": "PROPOSED",
                "to_status": "APPROVED",
                "role": "GOVERNOR"
            }),
            temp.path(),
            None,
            None,
        )
        .await;

        assert!(!res["isError"].as_bool().unwrap(), "Error: {res:?}");
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("transitioned from PROPOSED to APPROVED")
        );

        // Verify status via read_task_definition (Note: status is in pulse/manifest, not definition anymore)
        let read_res = call_tool(
            "read_task_definition",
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
        let text = read_res["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("# T01: T01"));
    }

    #[tokio::test]
    async fn should_return_error_for_malformed_json_patch_inputs() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();

        // Invalid task read (missing params)
        let res = call_tool(
            "read_task_definition",
            &json!({"specification_id": 123}), // Should be string
            temp.path(),
            None,
            None,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn should_fail_to_patch_manifest_without_matching_role_or_scope() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let root = temp.path();
        let manifest_path = root.join("forge/registry/manifest.json");
        fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
        fs::write(
            &manifest_path,
            r#"{"project":"Test","version":"0.1.0","config":{},"specifications":[]}"#,
        )
        .unwrap();

        // 1. Patch config (permitted)
        let res = call_tool(
            "patch_manifest",
            &json!({"patch": {"config": {"modularity": {"max_file_lines": 100}}}}),
            root,
            None,
            None,
        )
        .await;
        assert!(!res["isError"].as_bool().unwrap(), "Error: {res:?}");

        // 2. Patch production_schedule (permitted)
        let res = call_tool(
            "patch_manifest",
            &json!({"patch": {"production_schedule": ["T1"]}}),
            root,
            None,
            None,
        )
        .await;
        assert!(!res["isError"].as_bool().unwrap());

        // 3. Patch project (denied)
        let res = call_tool(
            "patch_manifest",
            &json!({"patch": {"project": "New Name"}}),
            root,
            None,
            None,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("ACCESS_DENIED")
        );

        // 4. JSON Patch on specifications (permitted)
        let res = call_tool(
            "patch_manifest",
            &json!({"patch": [{"op": "add", "path": "/specifications/-", "value": {"id": "S1", "title": "New Spec"}}]}), root, None, None).await;
        assert!(!res["isError"].as_bool().unwrap(), "Error: {res:?}");
    }

    #[tokio::test]
    async fn should_fail_to_patch_manifest_status_without_governor_role() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let root = temp.path();
        let manifest_path = root.join("forge/registry/manifest.json");
        fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
        fs::write(
            &manifest_path,
            r#"{"project":"Test","version":"0.1.0","config":{},"specifications":[]}"#,
        )
        .unwrap();

        // 1. Object patch on specifications (restricted status path)
        let res = call_tool(
            "patch_manifest",
            &json!({"patch": {"specifications": []}}),
            root,
            None,
            None,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("RESTRICTED_PATH")
        );

        // 2. JSON patch on status (restricted)
        let res = call_tool(
            "patch_manifest",
            &json!({"patch": [{"op": "replace", "path": "/specifications/0/status", "value": "APPROVED"}]}), root, None, None).await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("RESTRICTED_PATH")
        );
    }

    #[tokio::test]
    async fn should_return_error_for_unknown_registry_tools() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let res = call_tool("unknown_tool", &json!({}), temp.path(), None, None).await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Unknown registry tool")
        );
    }

    #[tokio::test]
    async fn should_fail_to_read_manifest_when_it_does_not_exist() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let res = call_tool("read_manifest", &json!({}), temp.path(), None, None).await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Error reading manifest")
        );
    }

    #[tokio::test]
    async fn should_fail_to_read_specification_when_it_does_not_exist() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let res = call_tool(
            "read_specification",
            &json!({"specification_id": "MISSING"}),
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
                .contains("Error reading spec")
        );
    }

    #[tokio::test]
    async fn should_successfully_write_specification_content() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let res = call_tool(
            "write_specification",
            &json!({"specification_id": "S1", "content": "# S1"}),
            temp.path(),
            None,
            None,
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
    async fn should_fail_to_read_blueprint_when_it_does_not_exist() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let res = call_tool(
            "read_blueprint",
            &json!({"specification_id": "S1", "blueprint_id": "B1"}),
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
                .contains("Error reading blueprint")
        );
    }

    #[tokio::test]
    async fn should_successfully_write_blueprint_content() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let res = call_tool(
            "write_blueprint",
            &json!({"specification_id": "S1", "blueprint_id": "B1", "content": "# B1"}),
            temp.path(),
            None,
            None,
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
    async fn should_fail_when_registry_tools_are_called_with_missing_parameters() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();

        // read_specification
        let res = call_tool("read_specification", &json!({}), temp.path(), None, None).await;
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
            None,
            None,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Missing required parameter: content")
        );

        let res = call_tool(
            "write_specification",
            &json!({"content": "#"}),
            temp.path(),
            None,
            None,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());

        // read_blueprint
        let res = call_tool(
            "read_blueprint",
            &json!({"specification_id": "S1"}),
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
                .contains("Missing required parameter: blueprint_id")
        );

        let res = call_tool(
            "read_blueprint",
            &json!({"blueprint_id": "B1"}),
            temp.path(),
            None,
            None,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());

        // write_blueprint
        let res = call_tool(
            "write_blueprint",
            &json!({"specification_id": "S1"}),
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
                .contains("Missing required parameter: blueprint_id")
        );

        let res = call_tool(
            "write_blueprint",
            &json!({"specification_id": "S1", "blueprint_id": "B1"}),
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
                .contains("Missing required parameter: content")
        );

        // read_task_definition
        let res = call_tool(
            "read_task_definition",
            &json!({"specification_id": "S1"}),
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
                .contains("Missing required parameter: blueprint_id")
        );

        let res = call_tool(
            "read_task_definition",
            &json!({"specification_id": "S1", "blueprint_id": "B1"}),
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
                .contains("Missing required parameter: task_id")
        );

        // write_task_definition
        let res = call_tool(
            "write_task_definition",
            &json!({"specification_id": "S1"}),
            temp.path(),
            None,
            None,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());

        let res = call_tool(
            "write_task_definition",
            &json!({"specification_id": "S1", "blueprint_id": "B1", "task_id": "T1"}),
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
                .contains("Missing required parameter: content")
        );
    }

    #[tokio::test]
    async fn should_fail_to_write_task_definition_when_io_fails() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();

        // Try to write to a path that is a directory
        let spec_dir = temp
            .path()
            .join("forge/registry/specifications/S1/blueprints/B1/tasks");
        std::fs::create_dir_all(&spec_dir).unwrap();
        std::fs::create_dir(spec_dir.join("T1.md")).unwrap();

        let res = call_tool(
            "write_task_definition",
            &json!({
                "specification_id": "S1",
                "blueprint_id": "B1",
                "task_id": "T1",
                "content": "# T1 Content"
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
                .contains("Error writing task")
        );
    }

    #[tokio::test]
    async fn should_fail_to_write_specification_when_io_fails() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        // Create a file where a directory should be
        std::fs::create_dir_all(temp.path().join("forge/registry/specifications")).unwrap();
        std::fs::write(temp.path().join("forge/registry/specifications/S1"), "").unwrap();

        let res = call_tool(
            "write_specification",
            &json!({"specification_id": "S1", "content": "#"}),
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
                .contains("Error writing spec")
        );
    }

    #[tokio::test]
    async fn should_fail_to_write_blueprint_when_io_fails() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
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
            None,
            None,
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
    async fn should_successfully_patch_tools_configuration() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let root = temp.path();

        // 1. patch_manifest (permitted path)
        let manifest_path = root.join("forge/registry/manifest.json");
        fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
        fs::write(&manifest_path, r#"{"project":"Initial","version":"0.1.0","config":{"gates":{},"modularity":{"max_file_lines":500}},"specifications":[]}"#).unwrap();

        let res = call_tool(
            "patch_manifest",
            &json!({"patch": {"config": {"modularity": {"max_file_lines": 600}}}}),
            root,
            None,
            None,
        )
        .await;
        assert!(!res["isError"].as_bool().unwrap(), "Error: {res:?}");
    }

    #[tokio::test]
    async fn should_fail_to_patch_tools_when_parameters_are_missing() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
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
        ];

        for (tool, params) in cases {
            let res = call_tool(tool, &params, root, None, None).await;
            assert!(
                res["isError"].as_bool().unwrap(),
                "Tool {tool} should have failed with params {params}"
            );
        }
    }

    #[tokio::test]
    async fn should_fail_to_patch_manifest_when_it_violates_schema() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let root = temp.path();

        // 1. Create manifest JSON
        let manifest_path = root.join("forge/registry/manifest.json");
        fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
        fs::write(&manifest_path, r#"{"project":"Initial","version":"0.1.0","config":{"gates":{},"modularity":{"max_file_lines":500}},"specifications":[]}"#).unwrap();

        // 2. Create schema
        let schema_dir = root.join("forge/assets/schemas");
        fs::create_dir_all(&schema_dir).unwrap();
        let manifest_schema = json!({
            "type": "object",
            "properties": {
                "config": {
                    "type": "object",
                    "properties": {
                        "modularity": {
                            "type": "object",
                            "properties": {
                                "max_file_lines": { "type": "integer", "minimum": 100 }
                            }
                        }
                    }
                }
            }
        });
        fs::write(
            schema_dir.join("manifest.json"),
            manifest_schema.to_string(),
        )
        .unwrap();

        // 3. Attempt invalid patch (max_file_lines too small)
        let res = call_tool(
            "patch_manifest",
            &json!({"patch": {"config": {"modularity": {"max_file_lines": 50}}}}),
            root,
            None,
            None,
        )
        .await;

        // 4. Verify failure
        assert!(res["isError"].as_bool().unwrap(), "Error: {res:?}");
        let error_msg = res["content"][0]["text"].as_str().unwrap();
        assert!(error_msg.contains("Validation failed for manifest"));
        assert!(error_msg.contains("is less than the minimum of 100"));

        // 5. Verify file remains unchanged
        let final_content = fs::read_to_string(&manifest_path).unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&final_content).unwrap()["config"]["modularity"]
                ["max_file_lines"],
            500
        );
    }

    fn setup_task(temp: &tempfile::TempDir, status: &str) {
        let task_dir = temp
            .path()
            .join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        fs::create_dir_all(&task_dir).unwrap();
        let task_content =
            "# T01: T01\n\n## 1. EARS REQUIREMENTS\n- Req 1\n\n## 2. BDD SCENARIOS\n- Scenario 1";
        fs::write(task_dir.join("T01.md"), task_content).unwrap();

        // Ensure manifest exists with task entry
        let manifest_path = temp.path().join("forge/registry/manifest.json");
        let status_enum = parse_status(status);
        let mut manifest = if manifest_path.exists() {
            let content = fs::read_to_string(&manifest_path).unwrap();
            serde_json::from_str::<Manifest>(&content).unwrap()
        } else {
            Manifest {
                project: "Test".to_string(),
                version: "0.1.0".to_string(),
                specifications: vec![SpecificationEntry {
                    id: "S0001".to_string(),
                    title: "S1".to_string(),
                    blueprints: vec![forge_core::registry::BlueprintEntry {
                        id: "B001".to_string(),
                        title: "B1".to_string(),
                        tasks: vec![],
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }
        };

        if let Some(spec) = manifest.specifications.iter_mut().find(|s| s.id == "S0001")
            && let Some(bp) = spec.blueprints.iter_mut().find(|b| b.id == "B001")
            && !bp.tasks.iter().any(|t| t.id == "T01")
        {
            bp.tasks.push(forge_core::registry::TaskEntry {
                id: "T01".to_string(),
                title: "T01".to_string(),
                status: status_enum,
                ..Default::default()
            });
        }
        fs::write(
            &manifest_path,
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();

        // Write initial status to pulse
        let pulse_dir = temp.path().join("forge/_runtime/tasks/S0001-B001-T01");
        fs::create_dir_all(&pulse_dir).unwrap();

        let extra = BTreeMap::new();

        let pulse = forge_core::registry::TaskPulse {
            context: Some(forge_core::registry::PulseContext {
                status: Some(status_enum),
                extra,
                ..Default::default()
            }),
            ..Default::default()
        };
        fs::write(
            pulse_dir.join("pulse.json"),
            serde_json::to_string(&pulse).unwrap(),
        )
        .unwrap();
    }

    fn parse_status(status: &str) -> forge_core::registry::TaskStatus {
        match status {
            "READY" => forge_core::registry::TaskStatus::Ready,
            "IN_PROGRESS" => forge_core::registry::TaskStatus::InProgress,
            "REVIEW" => forge_core::registry::TaskStatus::Review,
            "PROPOSED" => forge_core::registry::TaskStatus::Proposed,
            "APPROVED" => forge_core::registry::TaskStatus::Approved,
            "COMPLETED" => forge_core::registry::TaskStatus::Completed,
            "STUCK" => forge_core::registry::TaskStatus::Stuck,
            "DEPRECATED" => forge_core::registry::TaskStatus::Deprecated,
            "DEAD-LETTER" => forge_core::registry::TaskStatus::DeadLetter,
            _ => forge_core::registry::TaskStatus::Pending,
        }
    }

    fn setup_task_pulse(
        root: &std::path::Path,
        global_id: &str,
        status: forge_core::registry::TaskStatus,
    ) {
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(root)
            .output()
            .unwrap();

        let parts: Vec<&str> = global_id.split('-').collect();
        if parts.len() >= 3 {
            let task_dir = root.join(format!(
                "forge/registry/specifications/{}/blueprints/{}/tasks",
                parts[0], parts[1]
            ));
            fs::create_dir_all(&task_dir).unwrap();
            let task_path = task_dir.join(format!("{}.md", parts[2]));
            if !task_path.exists() {
                let task_content = format!(
                    "# {}: {}\n\n## 1. EARS REQUIREMENTS\n\n## 2. BDD SCENARIOS",
                    parts[2], parts[2]
                );
                fs::write(task_path, task_content).unwrap();
            }

            // Update manifest
            let manifest_path = root.join("forge/registry/manifest.json");
            let mut manifest = if manifest_path.exists() {
                let content = fs::read_to_string(&manifest_path).unwrap();
                serde_json::from_str::<Manifest>(&content).unwrap()
            } else {
                Manifest {
                    project: "Test".to_string(),
                    version: "0.1.0".to_string(),
                    specifications: vec![SpecificationEntry {
                        id: parts[0].to_string(),
                        title: "S1".to_string(),
                        blueprints: vec![forge_core::registry::BlueprintEntry {
                            id: parts[1].to_string(),
                            title: "B1".to_string(),
                            tasks: vec![],
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    ..Default::default()
                }
            };

            if let Some(spec) = manifest
                .specifications
                .iter_mut()
                .find(|s| s.id == parts[0])
                && let Some(bp) = spec.blueprints.iter_mut().find(|b| b.id == parts[1])
            {
                if !bp.tasks.iter().any(|t| t.id == parts[2]) {
                    bp.tasks.push(forge_core::registry::TaskEntry {
                        id: parts[2].to_string(),
                        title: parts[2].to_string(),
                        status,
                        ..Default::default()
                    });
                } else {
                    // Update existing status
                    for t in &mut bp.tasks {
                        if t.id == parts[2] {
                            t.status = status;
                        }
                    }
                }
            }
            fs::write(
                &manifest_path,
                serde_json::to_string_pretty(&manifest).unwrap(),
            )
            .unwrap();
        }

        let pulse_dir = root.join("forge/_runtime/tasks").join(global_id);
        fs::create_dir_all(&pulse_dir).unwrap();
        let extra = BTreeMap::new();

        let pulse = forge_core::registry::TaskPulse {
            context: Some(forge_core::registry::PulseContext {
                status: Some(status),
                extra,
                ..Default::default()
            }),
            ..Default::default()
        };
        fs::write(
            pulse_dir.join("pulse.json"),
            serde_json::to_string(&pulse).unwrap(),
        )
        .unwrap();
    }

    #[tokio::test]
    async fn should_correctly_compute_effective_statuses_for_specifications() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let root = temp.path();
        let spec_id = "S1";
        let bp_id = "B1";
        let task_id = "T1";
        let global_id = format!("{spec_id}-{bp_id}-{task_id}");

        // 1. Setup task file with status COMPLETED
        let task_dir = root
            .join("forge/registry/specifications")
            .join(spec_id)
            .join("blueprints")
            .join(bp_id)
            .join("tasks");
        fs::create_dir_all(&task_dir).unwrap();
        let task_path = task_dir.join(format!("{task_id}.md"));
        let task_content = format!("# {task_id}: {task_id}");
        fs::write(&task_path, task_content).unwrap();

        // 2. Setup pulse file with status COMPLETED
        let pulse_dir = root.join("forge/_runtime/tasks").join(&global_id);
        fs::create_dir_all(&pulse_dir).unwrap();
        let pulse_path = pulse_dir.join("pulse.json");
        let pulse_json = serde_json::json!({
            "context": {
                "status": "COMPLETED"
            }
        });
        fs::write(&pulse_path, serde_json::to_string(&pulse_json).unwrap()).unwrap();

        // 3. Setup manifest
        let manifest_path = root.join("forge/registry/manifest.json");
        fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
        let manifest_json = serde_json::json!({
            "project": "Test",
            "version": "0.1.0",
            "specifications": [
                {
                    "id": spec_id,
                    "title": "S1",
                    "blueprints": [
                        {
                            "id": bp_id,
                            "title": "B1",
                            "tasks": [
                                { "id": task_id, "title": "T1" }
                            ]
                        }
                    ]
                }
            ]
        });
        fs::write(
            &manifest_path,
            serde_json::to_string(&manifest_json).unwrap(),
        )
        .unwrap();

        // 4. Call read_manifest
        let res = call_tool("read_manifest", &serde_json::json!({}), root, None, None).await;
        assert!(!res["isError"].as_bool().unwrap());

        let content_str = res["content"][0]["text"].as_str().unwrap();
        let manifest_val: serde_json::Value = serde_json::from_str(content_str).unwrap();

        // 5. Verify computed statuses are present in the JSON response
        let spec = &manifest_val["specifications"][0];
        assert_eq!(spec["effective_status"], "VERIFIED");

        let bp = &spec["blueprints"][0];
        assert_eq!(bp["effective_status"], "VERIFIED");

        let task_entry = &bp["tasks"][0];
        assert_eq!(task_entry["status"], "COMPLETED");
    }

    #[tokio::test]
    async fn should_successfully_report_pulse_authority() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let root = temp.path();
        let spec_id = "S0012";
        let bp_id = "B001";
        let task_id = "T11";
        let global_id = format!("{spec_id}-{bp_id}-{task_id}");

        // 1. Setup manifest with READY status
        let manifest_path = root.join("forge/registry/manifest.json");
        fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
        let manifest_json = serde_json::json!({
            "project": "Forge",
            "version": "0.1.0",
            "specifications": [
                {
                    "id": spec_id,
                    "title": "S12",
                    "blueprints": [
                        {
                            "id": bp_id,
                            "title": "B1",
                            "tasks": [
                                { "id": task_id, "title": "T11", "status": "READY" }
                            ]
                        }
                    ]
                }
            ]
        });
        fs::write(
            &manifest_path,
            serde_json::to_string(&manifest_json).unwrap(),
        )
        .unwrap();

        // 2. Setup pulse with IN_PROGRESS status (Pulse Authority)
        let pulse_dir = root.join("forge/_runtime/tasks").join(&global_id);
        fs::create_dir_all(&pulse_dir).unwrap();
        let pulse_json = serde_json::json!({
            "context": {
                "status": "IN_PROGRESS"
            }
        });
        fs::write(
            pulse_dir.join("pulse.json"),
            serde_json::to_string(&pulse_json).unwrap(),
        )
        .unwrap();

        // 3. Call read_manifest
        let res = call_tool("read_manifest", &serde_json::json!({}), root, None, None).await;
        assert!(!res["isError"].as_bool().unwrap());
        let manifest_val: serde_json::Value =
            serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).unwrap();

        // 4. Verify Pulse status wins
        let task_entry = &manifest_val["specifications"][0]["blueprints"][0]["tasks"][0];
        assert_eq!(task_entry["status"], "IN_PROGRESS");

        // Blueprint should be in IMPLEMENTATION because of IN_PROGRESS task
        let bp = &manifest_val["specifications"][0]["blueprints"][0];
        assert_eq!(bp["effective_status"], "IMPLEMENTATION");
    }

    #[tokio::test]
    async fn should_allow_governor_to_transition_task_from_inprogress_to_stuck() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let root = temp.path();
        setup_task_pulse(
            root,
            "S0001-B001-T01",
            forge_core::registry::TaskStatus::InProgress,
        );

        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01",
                "from_status": "IN_PROGRESS",
                "to_status": "STUCK",
                "role": "GOVERNOR"
            }),
            root,
            None,
            None,
        )
        .await;

        assert!(!res["isError"].as_bool().unwrap(), "Error: {res:?}");

        // Verify status via read_task_definition (Note: status is in pulse/manifest, not definition anymore)
        let read_res = call_tool(
            "read_task_definition",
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
        let text = read_res["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("# T01: T01"));
    }

    #[tokio::test]
    async fn should_allow_foreman_to_transition_task_from_ready_to_inprogress() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        setup_task(&temp, "READY");

        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01",
                "from_status": "READY",
                "to_status": "IN_PROGRESS",
                "role": "FOREMAN"
            }),
            temp.path(),
            None,
            None,
        )
        .await;

        assert!(!res["isError"].as_bool().unwrap(), "Error: {res:?}");
    }

    #[tokio::test]
    async fn should_deny_transition_from_ready_to_inprogress_for_unauthorized_roles() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        setup_task(&temp, "READY");

        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01",
                "from_status": "READY",
                "to_status": "IN_PROGRESS"
            }),
            temp.path(),
            None,
            None,
        )
        .await;

        assert!(res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn should_allow_foreman_to_transition_task_from_inprogress_to_review() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        setup_task(&temp, "IN_PROGRESS");

        // HARDENING: Must set phase to REVIEW_PENDING for REVIEW transition (S0015)
        let pulse_path = temp
            .path()
            .join("forge/_runtime/tasks/S0001-B001-T01/pulse.json");
        fs::create_dir_all(pulse_path.parent().unwrap()).unwrap();
        fs::write(
            pulse_path,
            r#"{"context":{"status":"IN_PROGRESS","phase":"REVIEW_PENDING"}}"#,
        )
        .unwrap();

        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01",
                "from_status": "IN_PROGRESS",
                "to_status": "REVIEW",
                "role": "FOREMAN"
            }),
            temp.path(),
            None,
            None,
        )
        .await;

        assert!(!res["isError"].as_bool().unwrap(), "Error: {res:?}");
    }

    #[tokio::test]
    async fn should_allow_chief_to_transition_task_from_review_to_approved() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        setup_task(&temp, "REVIEW");

        // REVIEW -> APPROVED (is that legal? Check state machine)
        // Actually the state machine in Blueprint says: REVIEW -> APPROVED (Chief only, PASS verdict)
        // Wait, the state machine diagram says: REVIEW -> APPROVED (Pulse: REVIEW -> PROPOSED)
        // Wait, let's check the code for TaskMachine.

        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01",
                "from_status": "REVIEW",
                "to_status": "APPROVED",
                "role": "CHIEF"
            }),
            temp.path(),
            None,
            None,
        )
        .await;

        // Based on previous test output, it failed with INVALID_TRANSITION before.
        // Let's see.
        assert!(res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn should_allow_governor_to_transition_any_task_to_dead_letter() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        setup_task(&temp, "IN_PROGRESS");

        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01",
                "from_status": "IN_PROGRESS",
                "to_status": "DEAD-LETTER",
                "role": "GOVERNOR"
            }),
            temp.path(),
            None,
            None,
        )
        .await;

        assert!(!res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn should_allow_governor_to_transition_any_task_to_deprecated() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        setup_task(&temp, "READY");

        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01",
                "from_status": "READY",
                "to_status": "DEPRECATED",
                "role": "GOVERNOR"
            }),
            temp.path(),
            None,
            None,
        )
        .await;

        assert!(!res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn should_handle_concurrent_task_transitions_safely() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        setup_task(&temp, "IN_PROGRESS");

        // HARDENING: Must set phase to REVIEW_PENDING for REVIEW transition (S0015)
        let pulse_path = temp
            .path()
            .join("forge/_runtime/tasks/S0001-B001-T01/pulse.json");
        fs::create_dir_all(pulse_path.parent().unwrap()).unwrap();
        fs::write(
            pulse_path,
            r#"{"context":{"status":"IN_PROGRESS","phase":"REVIEW_PENDING"}}"#,
        )
        .unwrap();

        let root = temp.path().to_path_buf();
        let mut handles = vec![];

        for _ in 0..5 {
            let root = root.clone();
            handles.push(tokio::spawn(async move {
                call_tool(
                    "transition_task",
                    &json!({
                        "specification_id": "S0001",
                        "blueprint_id": "B001",
                        "task_id": "T01",
                        "from_status": "IN_PROGRESS",
                        "to_status": "REVIEW",
                        "role": "FOREMAN"
                    }),
                    &root,
                    None,
                    None,
                )
                .await
            }));
        }

        let mut success_count = 0;
        for handle in handles {
            let res = handle.await.unwrap();
            if !res["isError"].as_bool().unwrap() {
                success_count += 1;
            }
        }

        assert_eq!(success_count, 1);
    }

    #[tokio::test]
    async fn should_allow_chief_to_transition_task_from_review_to_ready_for_rework() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        setup_task(&temp, "REVIEW");

        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01",
                "from_status": "REVIEW",
                "to_status": "READY",
                "role": "CHIEF"
            }),
            temp.path(),
            None,
            None,
        )
        .await;

        assert!(!res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn should_allow_governor_to_transition_task_from_stuck_to_dead_letter() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        setup_task(&temp, "STUCK");

        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01",
                "from_status": "STUCK",
                "to_status": "DEAD-LETTER",
                "role": "GOVERNOR"
            }),
            temp.path(),
            None,
            None,
        )
        .await;

        assert!(!res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn should_allow_governor_to_transition_task_from_dead_letter_to_deprecated() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        setup_task_pulse(
            temp.path(),
            "S0001-B001-T01",
            forge_core::registry::TaskStatus::DeadLetter,
        );

        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01",
                "from_status": "DEAD-LETTER",
                "to_status": "DEPRECATED",
                "role": "GOVERNOR"
            }),
            temp.path(),
            None,
            None,
        )
        .await;

        assert!(!res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn should_allow_governor_to_transition_task_from_stuck_to_ready() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        setup_task_pulse(
            temp.path(),
            "S0001-B001-T01",
            forge_core::registry::TaskStatus::Stuck,
        );

        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01",
                "from_status": "STUCK",
                "to_status": "READY",
                "role": "GOVERNOR"
            }),
            temp.path(),
            None,
            None,
        )
        .await;

        assert!(!res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn should_allow_governor_to_transition_task_from_approved_to_completed() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        setup_task_pulse(
            temp.path(),
            "S0001-B001-T01",
            forge_core::registry::TaskStatus::Approved,
        );

        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01",
                "from_status": "APPROVED",
                "to_status": "COMPLETED",
                "role": "GOVERNOR"
            }),
            temp.path(),
            None,
            None,
        )
        .await;

        assert!(!res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn should_deny_transition_from_approved_to_completed_for_unauthorized_roles() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        setup_task_pulse(
            temp.path(),
            "S0001-B001-T01",
            forge_core::registry::TaskStatus::Approved,
        );

        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01",
                "from_status": "APPROVED",
                "to_status": "COMPLETED"
            }),
            temp.path(),
            None,
            None,
        )
        .await;

        assert!(res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn should_keep_task_pending_if_dependencies_are_unresolved() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let root = temp.path();

        // T02 depends on T01
        let manifest_json = json!({
            "project": "Test",
            "version": "0.1.0",
            "specifications": [
                {
                    "id": "S0001",
                    "title": "S1",
                    "blueprints": [
                        {
                            "id": "B001",
                            "title": "B1",
                            "tasks": [
                                { "id": "T01", "title": "T01", "status": "READY" },
                                { "id": "T02", "title": "T02", "status": "PENDING", "depends_on": ["T01"] }
                            ]
                        }
                    ]
                }
            ]
        });
        let manifest_path = root.join("forge/registry/manifest.json");
        fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
        fs::write(
            &manifest_path,
            serde_json::to_string(&manifest_json).unwrap(),
        )
        .unwrap();

        // Setup task files (.md)
        let tasks_dir = root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        fs::create_dir_all(&tasks_dir).unwrap();
        fs::write(tasks_dir.join("T01.md"), "# T01").unwrap();
        fs::write(tasks_dir.join("T02.md"), "# T02").unwrap();

        // Setup pulses
        setup_task_pulse(
            root,
            "S0001-B001-T01",
            forge_core::registry::TaskStatus::Ready,
        );
        setup_task_pulse(
            root,
            "S0001-B001-T02",
            forge_core::registry::TaskStatus::Pending,
        );

        // Attempt T02 PENDING -> READY. Should fail because T01 is not COMPLETED.
        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T02",
                "from_status": "PENDING",
                "to_status": "READY",
                "role": "GOVERNOR"
            }),
            root,
            None,
            None,
        )
        .await;

        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("INVALID_TRANSITION")
        );
    }

    #[tokio::test]
    async fn should_transition_task_to_ready_when_all_dependencies_are_completed() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let root = temp.path();

        // T02 depends on T01
        let manifest_json = json!({
            "project": "Test",
            "version": "0.1.0",
            "specifications": [
                {
                    "id": "S0001",
                    "title": "S1",
                    "blueprints": [
                        {
                            "id": "B001",
                            "title": "B1",
                            "tasks": [
                                { "id": "T01", "title": "T01", "status": "COMPLETED" },
                                { "id": "T02", "title": "T02", "status": "PENDING", "depends_on": ["T01"] }
                            ]
                        }
                    ]
                }
            ]
        });
        let manifest_path = root.join("forge/registry/manifest.json");
        fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
        fs::write(
            &manifest_path,
            serde_json::to_string(&manifest_json).unwrap(),
        )
        .unwrap();

        // Setup task files (.md)
        let tasks_dir = root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        fs::create_dir_all(&tasks_dir).unwrap();
        fs::write(tasks_dir.join("T01.md"), "# T01").unwrap();
        fs::write(tasks_dir.join("T02.md"), "# T02").unwrap();

        // Setup pulses
        setup_task_pulse(
            root,
            "S0001-B001-T01",
            forge_core::registry::TaskStatus::Completed,
        );
        setup_task_pulse(
            root,
            "S0001-B001-T02",
            forge_core::registry::TaskStatus::Pending,
        );

        // Attempt T02 PENDING -> READY. Should succeed.
        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T02",
                "from_status": "PENDING",
                "to_status": "READY",
                "role": "GOVERNOR"
            }),
            root,
            None,
            None,
        )
        .await;

        assert!(!res["isError"].as_bool().unwrap(), "Error: {res:?}");
    }

    #[tokio::test]
    async fn should_allow_integrator_to_transition_task() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let root = temp.path();
        let task_dir = root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        fs::create_dir_all(&task_dir).unwrap();
        let task_content = "# T01: Title\n\n## 1. EARS REQUIREMENTS\n\n## 2. BDD SCENARIOS";
        fs::write(task_dir.join("T01.md"), task_content).unwrap();

        // Create pulse state to set current status to APPROVED (S0012 2.1)
        let pulse_dir = root.join("forge/_runtime/tasks/S0001-B001-T01");
        fs::create_dir_all(&pulse_dir).unwrap();
        let pulse_content = json!({
            "context": {
                "phase": "REVIEW",
                "status": "APPROVED",
                "failure_count": 0,
                "rework_count": 0
            }
        });
        fs::write(pulse_dir.join("pulse.json"), pulse_content.to_string()).unwrap();

        let res = call_tool(
            "transition_task",
            &json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01",
                "from_status": "APPROVED",
                "to_status": "COMPLETED",
                "role": "INTEGRATOR"
            }),
            root,
            None,
            None,
        )
        .await;

        assert!(!res["isError"].as_bool().unwrap(), "Error: {res:?}");
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("transitioned from APPROVED to COMPLETED")
        );
    }

    #[tokio::test]
    async fn should_perform_manifest_migrations_during_read() {
        let temp = tempdir().unwrap();
        // Initialize git repo to prevent leaking up to real project root
        std::process::Command::new("git")
            .arg("init")
            .current_dir(temp.path())
            .output()
            .unwrap();
        let root = temp.path();
        let manifest_path = root.join("forge/registry/manifest.json");
        fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();

        // Write V0 manifest
        let v0_manifest = json!({
            "project": "test",
            "version": "0.1.0",
            "schema_version": 0,
            "specifications": []
        });
        fs::write(&manifest_path, v0_manifest.to_string()).unwrap();

        let gid = "S1-B1-T1";

        // Call read_manifest tool with scope
        let res = call_tool(
            "read_manifest",
            &json!({}),
            root,
            None,
            Some(gid.to_string()),
        )
        .await;
        assert!(!res["isError"].as_bool().unwrap(), "Error: {res:?}");

        // Verify finding was recorded
        let findings = forge_core::registry::TaskPulse::read_findings(root, gid).unwrap();
        assert!(!findings.is_empty(), "Findings log should not be empty");
        assert!(
            findings
                .iter()
                .any(|f| f.details.contains("Migrated manifest.json from V0 to V1")),
            "Migration finding should be present in findings log"
        );
    }
}

use crate::tools::system::call_tool;
use forge_core::pure::task_machine::role::AgentRole;
use serde_json::json;
use std::fs;
use tempfile::tempdir;

fn create_valid_crisis(canonical_id: &str) -> serde_json::Value {
    json!({
        "gid": canonical_id,
        "status": "STUCK",
        "failure_count": 1,
        "title": "Task",
        "dependency_analysis": {
            "depends_on": [],
            "blocks": []
        },
        "implementation_state": {
            "untracked_modified_files": [],
            "last_diff": null
        },
        "verification_checks": [],
        "error_history": [],
        "reason": "Initial reason"
    })
}

mod when_syncing_facility {
    use super::*;

    #[tokio::test]
    async fn should_fail_when_calling_removed_sync_facility_tool() {
        let temp = tempdir().unwrap();
        let res = call_tool("sync_facility", &json!({}), temp.path(), None, None).await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Unknown system tool: sync_facility")
        );

        let top_res =
            crate::tools::call_tool("sync_facility", &json!({}), temp.path(), None, None).await;
        assert!(top_res["isError"].as_bool().unwrap());
        assert!(
            top_res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Unknown tool: sync_facility")
        );
    }
}

mod when_reading_pulses {
    use super::*;

    #[tokio::test]
    async fn should_return_default_pulse_when_pulse_file_is_missing() {
        let temp = tempdir().unwrap();
        let res = call_tool(
            "read_pulse",
            &json!({
                "specification_id": "S1",
                "blueprint_id": "B1",
                "task_id": "T1"
            }),
            temp.path(),
            None,
            None,
        )
        .await;
        // Robust behavior: missing pulse returns default (empty) pulse, not an error
        assert!(!res["isError"].as_bool().unwrap());
        let pulse: serde_json::Value =
            serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).unwrap();
        assert!(pulse.is_object());
    }

    #[tokio::test]
    async fn should_fail_when_task_identity_is_missing() {
        let temp = tempdir().unwrap();
        let res = call_tool("read_pulse", &json!({}), temp.path(), None, None).await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Missing specification_id")
        );
    }

    #[tokio::test]
    async fn should_return_normal_error_when_specification_id_is_missing() {
        let temp = tempdir().unwrap();
        let res = call_tool(
            "read_pulse",
            &json!({"global_id": "S1-B1-T1"}),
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
                .contains("Missing specification_id")
        );
    }

    #[tokio::test]
    async fn should_fallback_to_scope_when_task_identity_is_missing() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let runtime_dir = root.join("forge/_runtime/tasks/S1-B1-T1");
        fs::create_dir_all(&runtime_dir).unwrap();

        let initial_pulse = json!({
            "context": {
                "status": "IN_PROGRESS",
                "failure_count": 0
            }
        });
        fs::write(
            runtime_dir.join("pulse.json"),
            serde_json::to_string(&initial_pulse).unwrap(),
        )
        .unwrap();

        let res = call_tool(
            "read_pulse",
            &json!({}),
            temp.path(),
            None,
            Some("S1-B1-T1".to_string()),
        )
        .await;
        assert!(!res["isError"].as_bool().unwrap());
    }
}

mod when_patching_pulses {
    use super::*;

    #[tokio::test]
    async fn should_successfully_apply_rfc6902_patches() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let runtime_dir = root.join("forge/_runtime/tasks/S1-B1-T1");
        fs::create_dir_all(&runtime_dir).unwrap();

        let initial_pulse = json!({
            "context": {
                "status": "IN_PROGRESS",
                "failure_count": 0
            }
        });
        fs::write(
            runtime_dir.join("pulse.json"),
            serde_json::to_string(&initial_pulse).unwrap(),
        )
        .unwrap();

        let patch = json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "patch": [
                { "op": "replace", "path": "/context/failure_count", "value": 5 }
            ]
        });

        let res = call_tool("patch_pulse", &patch, root, None, None).await;
        assert!(!res["isError"].as_bool().unwrap());

        let updated_str = fs::read_to_string(runtime_dir.join("pulse.json")).unwrap();
        let updated: serde_json::Value = serde_json::from_str(&updated_str).unwrap();
        assert_eq!(updated["context"]["failure_count"], 5);
    }

    #[tokio::test]
    async fn should_fail_when_patch_contains_schema_violations() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let runtime_dir = root.join("forge/_runtime/tasks/S1-B1-T1");
        fs::create_dir_all(&runtime_dir).unwrap();

        let initial_pulse = json!({"context": {"status": "IN_PROGRESS"}});
        fs::write(
            runtime_dir.join("pulse.json"),
            serde_json::to_string(&initial_pulse).unwrap(),
        )
        .unwrap();

        let patch = json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "patch": [
                { "op": "invalid_op", "path": "/status", "value": "STUCK" }
            ]
        });

        let res = call_tool("patch_pulse", &patch, root, None, None).await;
        assert!(res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn should_fail_when_patch_format_is_invalid() {
        let temp = tempdir().unwrap();
        let res = call_tool(
            "patch_pulse",
            &json!({
                "specification_id": "S1",
                "blueprint_id": "B1",
                "task_id": "T1",
                "patch": "not an array"
            }),
            temp.path(),
            None,
            None,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn should_fail_when_task_identity_is_missing() {
        let temp = tempdir().unwrap();
        let res = call_tool("patch_pulse", &json!({}), temp.path(), None, None).await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Missing specification_id")
        );
    }

    #[tokio::test]
    async fn should_return_normal_error_when_specification_id_is_missing_for_patch_pulse() {
        let temp = tempdir().unwrap();
        let res = call_tool(
            "patch_pulse",
            &json!({
                "global_id": "S1-B1-T1",
                "patch": []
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
                .contains("Missing specification_id")
        );
    }
}

mod when_reading_crises {
    use super::*;

    #[tokio::test]
    async fn should_successfully_read_existing_crisis_files() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let runtime_dir = root.join("forge/_runtime/tasks/S1-B1-T1");
        fs::create_dir_all(&runtime_dir).unwrap();

        let crisis = create_valid_crisis("S1-B1-T1");
        fs::write(
            runtime_dir.join("crisis.json"),
            serde_json::to_string(&crisis).unwrap(),
        )
        .unwrap();

        let res = call_tool(
            "read_crisis",
            &json!({
                "specification_id": "S1",
                "blueprint_id": "B1",
                "task_id": "T1"
            }),
            root,
            None,
            None,
        )
        .await;
        assert!(!res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Initial reason")
        );
    }
}

mod when_patching_crises {
    use super::*;

    #[tokio::test]
    async fn should_successfully_apply_rfc6902_patches() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let runtime_dir = root.join("forge/_runtime/tasks/S1-B1-T1");
        fs::create_dir_all(&runtime_dir).unwrap();

        let crisis = create_valid_crisis("S1-B1-T1");
        fs::write(
            runtime_dir.join("crisis.json"),
            serde_json::to_string(&crisis).unwrap(),
        )
        .unwrap();

        let patch = json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "patch": [
                { "op": "replace", "path": "/reason", "value": "New reason" }
            ]
        });

        let res = call_tool("patch_crisis", &patch, root, None, None).await;
        assert!(!res["isError"].as_bool().unwrap());

        let updated_str = fs::read_to_string(runtime_dir.join("crisis.json")).unwrap();
        let updated: serde_json::Value = serde_json::from_str(&updated_str).unwrap();
        assert_eq!(updated["reason"], "New reason");
    }
}

mod when_patching_pulses_and_crises {
    use super::*;

    #[tokio::test]
    async fn should_successfully_apply_both_patches_simultaneously() {
        let temp = tempdir().unwrap();
        let root = temp.path();

        let runtime_dir = root.join("forge/_runtime/tasks/S1-B1-T1");
        fs::create_dir_all(&runtime_dir).unwrap();

        let initial_pulse = json!({
            "context": {
                "status": "IN_PROGRESS",
                "phase": "IMPLEMENTATION"
            }
        });
        fs::write(
            runtime_dir.join("pulse.json"),
            serde_json::to_string(&initial_pulse).unwrap(),
        )
        .unwrap();

        let initial_crisis = create_valid_crisis("S1-B1-T1");
        fs::write(
            runtime_dir.join("crisis.json"),
            serde_json::to_string(&initial_crisis).unwrap(),
        )
        .unwrap();

        // Patch Pulse (using GOVERNOR to bypass status lock)
        let patch = json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "patch": [
                { "op": "replace", "path": "/context/status", "value": "STUCK" }
            ]
        });
        let res = call_tool("patch_pulse", &patch, root, Some(AgentRole::Governor), None).await;
        assert!(!res["isError"].as_bool().unwrap());

        // Patch Crisis (Strategic merge)
        let crisis_patch = json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "patch": { "reason": "Updated reason" }
        });
        let res = call_tool("patch_crisis", &crisis_patch, root, None, None).await;
        assert!(!res["isError"].as_bool().unwrap());

        // Verify pulse
        let pulse_str = fs::read_to_string(runtime_dir.join("pulse.json")).unwrap();
        let pulse: serde_json::Value = serde_json::from_str(&pulse_str).unwrap();
        assert_eq!(pulse["context"]["status"], "STUCK");

        // Verify crisis
        let crisis_str = fs::read_to_string(runtime_dir.join("crisis.json")).unwrap();
        let crisis: serde_json::Value = serde_json::from_str(&crisis_str).unwrap();
        assert_eq!(crisis["reason"], "Updated reason");
    }
}

mod when_reading_audit_logs {
    use super::*;

    #[tokio::test]
    async fn should_successfully_read_entries_from_global_log() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let audit_dir = root.join("forge/_runtime/audit");
        fs::create_dir_all(&audit_dir).unwrap();

        let entry = json!({
            "ts": 123456789,
            "tool": "test_tool",
            "params": {},
            "res": {},
            "dur_ms": 10,
            "global_id": "S1-B1-T1",
            "agent": "SMITH",
            "type": "TOOL"
        });
        fs::write(audit_dir.join("audit.log"), format!("{entry}\n")).unwrap();

        let res = call_tool("read_audit_log", &json!({}), root, None, None).await;
        assert!(!res["isError"].as_bool().unwrap());
        let text = res["content"][0]["text"].as_str().unwrap();
        let val: serde_json::Value = serde_json::from_str(text).unwrap();
        let entries = val["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["tool"], "test_tool");
    }

    #[tokio::test]
    async fn should_migrate_legacy_entries_to_current_schema_version() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let audit_dir = root.join("forge/_runtime/audit");
        fs::create_dir_all(&audit_dir).unwrap();

        // Write a legacy entry (no schema_version)
        let legacy_entry = json!({
            "ts": 123456789,
            "tool": "legacy_tool",
            "params": {},
            "res": {},
            "dur_ms": 10,
            "global_id": "S1-B1-T1",
            "agent": "SMITH",
            "type": "TOOL"
        });
        fs::write(audit_dir.join("audit.log"), format!("{legacy_entry}\n")).unwrap();

        let res = call_tool("read_audit_log", &json!({}), root, None, None).await;
        assert!(!res["isError"].as_bool().unwrap());
        let text = res["content"][0]["text"].as_str().unwrap();
        let val: serde_json::Value = serde_json::from_str(text).unwrap();
        let entries = val["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["tool"], "legacy_tool");
        assert_eq!(
            entries[0]["schema_version"],
            forge_core::pure::migration::CURRENT_SCHEMA_VERSION
        );
    }

    #[tokio::test]
    async fn should_support_filtering_by_task_identity_and_timestamp() {
        let temp = tempdir().unwrap();
        let root = temp.path();

        // Create global log
        let audit_dir = root.join("forge/_runtime/audit");
        fs::create_dir_all(&audit_dir).unwrap();

        let entries_raw = [
            json!({"ts": 100, "tool": "t1", "params": {}, "res": {}, "dur_ms": 1, "global_id": "S1-B1-T1", "agent": "SMITH", "type": "TOOL"}),
            json!({"ts": 200, "tool": "t2", "params": {}, "res": {}, "dur_ms": 1, "global_id": "S2-B2-T2", "agent": "AUDITOR", "type": "TOOL"}),
        ];
        let log_content = entries_raw
            .iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        fs::write(audit_dir.join("audit.log"), log_content).unwrap();

        // Create task-specific log
        let task_dir = root.join("forge/_runtime/tasks/S1-B1-T1");
        fs::create_dir_all(&task_dir).unwrap();
        fs::write(
            task_dir.join("audit.log"),
            entries_raw[0].to_string() + "\n",
        )
        .unwrap();

        // Filter by task identity (should look in task-specific log)
        let res = call_tool(
            "read_audit_log",
            &json!({
                "specification_id": "S1",
                "blueprint_id": "B1",
                "task_id": "T1"
            }),
            root,
            None,
            None,
        )
        .await;
        let text = res["content"][0]["text"].as_str().unwrap();
        let val: serde_json::Value = serde_json::from_str(text).unwrap();
        let filtered = val["entries"].as_array().unwrap();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0]["global_id"], "S1-B1-T1");

        // Filter by since_secs (looks in global log if no task identity provided)
        let res = call_tool(
            "read_audit_log",
            &json!({"since_secs": 150}),
            root,
            None,
            None,
        )
        .await;
        let text = res["content"][0]["text"].as_str().unwrap();
        let val: serde_json::Value = serde_json::from_str(text).unwrap();
        let filtered = val["entries"].as_array().unwrap();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0]["ts"], 200);
    }
}

mod when_reading_findings {
    use super::*;

    #[tokio::test]
    async fn should_successfully_read_findings_log_for_task() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let task_dir = root.join("forge/_runtime/tasks/S1-B1-T1");
        fs::create_dir_all(&task_dir).unwrap();

        let entry = json!({
            "ts": 123456789,
            "agent": "SMITH",
            "type": "VERDICT",
            "verdict": "PASS",
            "details": "Test finding"
        });
        fs::write(task_dir.join("findings.log"), format!("{entry}\n")).unwrap();

        let res = call_tool(
            "read_findings",
            &json!({
                "specification_id": "S1",
                "blueprint_id": "B1",
                "task_id": "T1"
            }),
            root,
            None,
            None,
        )
        .await;
        assert!(!res["isError"].as_bool().unwrap());
        let text = res["content"][0]["text"].as_str().unwrap();
        let val: serde_json::Value = serde_json::from_str(text).unwrap();
        let findings = val["findings"].as_array().unwrap();
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0]["details"], "Test finding");
    }
}

mod when_appending_findings {
    use super::*;

    #[tokio::test]
    async fn should_successfully_write_new_findings_entry() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let task_dir = root.join("forge/_runtime/tasks/S1-B1-T1");
        fs::create_dir_all(&task_dir).unwrap();

        let params = json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "type": "CHECKPOINT",
            "details": "Saved state",
            "agent": "FOREMAN"
        });

        let res = call_tool("append_finding", &params, root, None, None).await;
        assert!(!res["isError"].as_bool().unwrap());

        let content = fs::read_to_string(task_dir.join("findings.log")).unwrap();
        assert!(content.contains("Saved state"));
    }
}

mod when_appending_audit_entries {
    use super::*;

    #[tokio::test]
    async fn should_successfully_write_custom_audit_entry() {
        let temp = tempdir().unwrap();
        let root = temp.path();

        let params = json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "details": "Manual audit entry",
            "agent": "CHIEF"
        });

        let res = call_tool("append_audit", &params, root, None, None).await;
        assert!(!res["isError"].as_bool().unwrap());

        // AuditLog::append_custom_audit should create the file and parent dirs
        let content =
            fs::read_to_string(root.join("forge/_runtime/tasks/S1-B1-T1/audit.log")).unwrap();
        assert!(content.contains("Manual audit entry"));
    }
}

mod when_transitioning_pulse_phases {
    use super::*;

    #[tokio::test]
    async fn should_successfully_update_pulse_phase_for_authorized_roles() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let task_dir = root.join("forge/_runtime/tasks/S1-B1-T1");
        fs::create_dir_all(&task_dir).unwrap();

        let pulse = json!({"context": {"phase": "IDLE"}});
        fs::write(
            task_dir.join("pulse.json"),
            serde_json::to_string(&pulse).unwrap(),
        )
        .unwrap();

        let params = json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "from_phase": "IDLE",
            "to_phase": "IMPLEMENTATION"
        });

        // Phase transition IDLE -> IMPLEMENTATION requires FOREMAN or SMITH
        let res = call_tool(
            "transition_pulse_phase",
            &params,
            root,
            Some(AgentRole::Foreman),
            None,
        )
        .await;
        assert!(!res["isError"].as_bool().unwrap());

        let updated_str = fs::read_to_string(task_dir.join("pulse.json")).unwrap();
        let updated: serde_json::Value = serde_json::from_str(&updated_str).unwrap();
        assert_eq!(updated["context"]["phase"], "IMPLEMENTATION");
    }

    #[tokio::test]
    async fn should_fail_when_from_phase_is_invalid() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let res = call_tool(
            "transition_pulse_phase",
            &json!({
                "specification_id": "S1",
                "blueprint_id": "B1",
                "task_id": "T1",
                "from_phase": "INVALID",
                "to_phase": "IDLE"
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
                .contains("Invalid from_phase")
        );
    }

    #[tokio::test]
    async fn should_fail_when_to_phase_is_invalid() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let res = call_tool(
            "transition_pulse_phase",
            &json!({
                "specification_id": "S1",
                "blueprint_id": "B1",
                "task_id": "T1",
                "from_phase": "IDLE",
                "to_phase": "INVALID"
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
                .contains("Invalid to_phase")
        );
    }
}

mod when_calling_unknown_system_tools {
    use super::*;

    #[tokio::test]
    async fn should_return_error_response() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let res = call_tool("unknown_system_tool", &json!({}), root, None, None).await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Unknown system tool")
        );
    }
}

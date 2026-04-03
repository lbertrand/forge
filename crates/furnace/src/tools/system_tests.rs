use crate::tools::system::call_tool;
use forge_core::registry::{Manifest, TaskPulse};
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

    let res = call_tool(
        "facility_set_phase",
        &json!({"phase": "PLANNING"}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("automatically")
    );
}

#[tokio::test]
async fn test_facility_sync_routing() {
    let temp = tempdir().unwrap();
    // Setup minimal forge env for sync
    std::fs::create_dir_all(temp.path().join("forge/registry")).unwrap();
    std::fs::write(
        temp.path().join("forge/registry/manifest.json"),
        r#"{"project":"T","version":"1","specifications":[]}"#,
    )
    .unwrap();

    let res = call_tool("facility_sync", &json!({}), temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Facility synchronization complete")
    );
}

#[tokio::test]
async fn test_check_module_health_not_found() {
    let temp = tempdir().unwrap();
    let res = call_tool(
        "check_module_health",
        &json!({"path": "missing.rs"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("File not found")
    );
}

#[tokio::test]
async fn test_system_unknown_tool() {
    let temp = tempdir().unwrap();
    let res = call_tool("unknown_tool", &json!({}), temp.path()).await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Unknown system tool")
    );
}

#[tokio::test]
async fn test_facility_set_phase_no_op() {
    let temp = tempdir().unwrap();

    let res = call_tool(
        "facility_set_phase",
        &json!({"phase": "PLANNING"}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("automatically")
    );
}

#[tokio::test]
async fn test_check_module_health_success() {
    let temp = tempdir().unwrap();
    let file_path = temp.path().join("test.rs");
    std::fs::write(&file_path, "struct A; enum B { C } fn d() {} impl A {}").unwrap();

    // Setup manifest for limit
    let manifest_dir = temp.path().join("forge/registry");
    std::fs::create_dir_all(&manifest_dir).unwrap();
    let manifest = forge_core::registry::Manifest {
        config: forge_core::registry::FacilityConfig {
            modularity: forge_core::registry::ModularityConfig {
                max_file_lines: 100,
            },
            ..Default::default()
        },
        ..Default::default()
    };
    std::fs::write(
        manifest_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    let res = call_tool(
        "check_module_health",
        &json!({"path": "test.rs"}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    let output = res["content"][0]["text"].as_str().unwrap();
    assert!(output.contains("\"structs\": 1"));
}

#[tokio::test]
async fn test_check_module_health_toon_manifest() {
    let temp = tempdir().unwrap();
    let file_path = temp.path().join("test.rs");
    std::fs::write(&file_path, "struct A;").unwrap();

    // Setup manifest in TOON
    let manifest_dir = temp.path().join("forge/registry");
    std::fs::create_dir_all(&manifest_dir).unwrap();
    let manifest = forge_core::registry::Manifest {
        config: forge_core::registry::FacilityConfig {
            modularity: forge_core::registry::ModularityConfig { max_file_lines: 10 },
            ..Default::default()
        },
        ..Default::default()
    };
    let toon_content = toon_format::encode_default(&manifest).unwrap();
    std::fs::write(manifest_dir.join("manifest.toon"), toon_content).unwrap();

    let res = call_tool(
        "check_module_health",
        &json!({"path": "test.rs"}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_pulse_state_tools() {
    let temp = tempdir().unwrap();
    let task_id = "T1";

    let state = json!({
        "task_id": task_id,
        "state": {
            "context": {
                "failure_count": 0
            }
        }
    });
    let res = call_tool("write_pulse_state", &state, temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("patched")
    );

    // Patching: add a step
    let patch = json!({
        "task_id": task_id,
        "state": {
            "context": {
                "completed_steps": ["step1"]
            }
        }
    });
    let res = call_tool("write_pulse_state", &patch, temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());

    // 2. Read pulse state and verify merge
    let res = call_tool(
        "read_pulse_state",
        &json!({"task_id": task_id}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    let output = res["content"][0]["text"].as_str().unwrap();
    assert!(output.contains("failure_count"));
    assert!(output.contains("step1"));

    // 3. Read missing pulse state
    let res = call_tool(
        "read_pulse_state",
        &json!({"task_id": "MISSING"}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(res["content"][0]["text"].as_str().unwrap().contains("{}")); // Default TaskPulse serializes to {}

    // 4. Write invalid pulse state format (state should be an object, not a string)
    let res = call_tool(
        "write_pulse_state",
        &json!({"task_id": task_id, "state": "invalid"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Invalid pulse state format")
    );
}

#[tokio::test]
async fn test_pulse_state_toon() {
    let temp = tempdir().unwrap();
    let task_id = "T1";
    let pulse_dir = temp.path().join("forge/.runtime/pulses");
    std::fs::create_dir_all(&pulse_dir).unwrap();

    let pulse = TaskPulse {
        context: Some(forge_core::registry::PulseContext {
            current_phase: "TEST".to_string(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let toon_content = toon_format::encode_default(&pulse).unwrap();
    std::fs::write(pulse_dir.join(format!("{}.toon", task_id)), toon_content).unwrap();

    let res = call_tool(
        "read_pulse_state",
        &json!({"task_id": task_id}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    let output = res["content"][0]["text"].as_str().unwrap();
    assert!(output.contains("TEST"));
}

#[tokio::test]
async fn test_read_audit_log() {
    let temp = tempdir().unwrap();
    let forge_dir = temp.path().join("forge");
    let audit_dir = forge_dir.join(".runtime/audit");
    std::fs::create_dir_all(&audit_dir).unwrap();

    let entry = forge_core::audit::AuditEntry {
        timestamp_secs: 100,
        tool: "test_tool".to_string(),
        parameters: json!({}),
        result: json!({}),
        duration_ms: 10,
        task_id: Some("T1".to_string()),
        requirement_id: Some("RE-01".to_string()),
    };
    let line = serde_json::to_string(&entry).unwrap() + "\n";
    std::fs::write(audit_dir.join("audit.log"), line).unwrap();

    // 1. Read by task_id
    let res = call_tool("read_audit_log", &json!({"task_id": "T1"}), temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());
    let output = res["content"][0]["text"].as_str().unwrap();
    assert!(output.contains("\"task_id\": \"T1\""));

    // 2. Read by requirement_id
    let res = call_tool(
        "read_audit_log",
        &json!({"requirementId": "RE-01"}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    let output = res["content"][0]["text"].as_str().unwrap();
    assert!(output.contains("\"requirement_id\": \"RE-01\""));

    // 3. Read no results
    let res = call_tool(
        "read_audit_log",
        &json!({"task_id": "MISSING"}),
        temp.path(),
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert_eq!(res["content"][0]["text"].as_str().unwrap(), "[]");

    // 4. Read all (no filters)
    let res = call_tool("read_audit_log", &json!({}), temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());
    let output = res["content"][0]["text"].as_str().unwrap();
    assert!(output.contains("\"task_id\": \"T1\""));
}

#[tokio::test]
async fn test_read_pulse_state_invalid_json() {
    let temp = tempdir().unwrap();
    let task_id = "T1";
    let forge_dir = temp.path().join("forge");
    let pulse_dir = forge_dir.join(".runtime/pulses");
    std::fs::create_dir_all(&pulse_dir).unwrap();
    std::fs::write(pulse_dir.join(format!("{}.json", task_id)), "INVALID JSON").unwrap();

    let res = call_tool(
        "read_pulse_state",
        &json!({"task_id": task_id}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Failed to read pulse state")
    );
}

#[tokio::test]
async fn test_write_pulse_state_write_fail() {
    let temp = tempdir().unwrap();
    let task_id = "T1";

    // Create the directory as a file to trigger error
    let forge_dir = temp.path().join("forge");
    let pulse_dir = forge_dir.join(".runtime/pulses");
    std::fs::create_dir_all(pulse_dir.parent().unwrap()).unwrap();
    std::fs::write(&pulse_dir, "NOT A DIR").unwrap();

    let state = json!({
        "task_id": task_id,
        "state": {
            "context": {
                "failure_count": 0
            }
        }
    });
    let res = call_tool("write_pulse_state", &state, temp.path()).await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Failed to write pulse state")
    );
}

#[tokio::test]
async fn test_write_pulse_state_metadata_injection() {
    let temp = tempdir().unwrap();
    let task_id = "T1";

    let state = json!({
        "task_id": task_id,
        "state": {
            "findings": [{ "details": "f1", "agent": "", "timestamp_secs": 0, "verdict": "SUCCESS" }],
            "memory": [{ "insight": "l1", "agent": "", "timestamp_secs": 0, "category": "technical" }],
            "checkpoints": [{ "description": "cp1", "timestamp_secs": 0, "phase": "IMPLEMENTATION" }]
        }
    });

    let res = call_tool("write_pulse_state", &state, temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());

    // Read it back
    let res = call_tool(
        "read_pulse_state",
        &json!({"task_id": task_id}),
        temp.path(),
    )
    .await;
    let pulse_str = res["content"][0]["text"].as_str().unwrap();
    let pulse: forge_core::registry::TaskPulse = serde_json::from_str(pulse_str).unwrap();

    assert!(!pulse.findings[0].agent.is_empty());
    assert!(pulse.findings[0].timestamp_secs > 0);
}

#[tokio::test]
async fn test_read_audit_log_not_exists() {
    let temp = tempdir().unwrap();
    let res = call_tool("read_audit_log", &json!({}), temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());
    assert_eq!(res["content"][0]["text"], "[]");
}

#[tokio::test]
async fn test_check_module_health_violation() {
    let temp = tempdir().unwrap();
    let file_path = temp.path().join("test.rs");
    // 5 lines
    std::fs::write(&file_path, "1\n2\n3\n4\n5\n").unwrap();

    // Setup manifest with limit 2
    let manifest_dir = temp.path().join("forge/registry");
    std::fs::create_dir_all(&manifest_dir).unwrap();
    let manifest = forge_core::registry::Manifest {
        config: forge_core::registry::FacilityConfig {
            modularity: forge_core::registry::ModularityConfig { max_file_lines: 2 },
            ..Default::default()
        },
        ..Default::default()
    };
    std::fs::write(
        manifest_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    let res = call_tool(
        "check_module_health",
        &json!({"path": "test.rs"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_lowercase()
            .contains("modularity violation")
    );
}

#[tokio::test]
async fn test_write_pulse_state_no_agent_env() {
    let temp = tempdir().unwrap();
    // Ensure the env var is NOT set
    unsafe {
        std::env::remove_var("FORGE_AGENT_ROLE");
    }
    let state = json!({
        "task_id": "T1",
        "state": {
            "context": { "failure_count": 0 }
        }
    });
    let res = call_tool("write_pulse_state", &state, temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());
}

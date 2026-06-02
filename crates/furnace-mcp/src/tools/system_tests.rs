use crate::tools::system::call_tool;
use forge_core::registry::Manifest;
use serde_json::json;
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_facility_set_phase() {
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
        ..Default::default()
    };
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let res = call_tool(
        "set_facility_phase",
        &json!({"phase": "PLANNING"}),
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
            .contains("automatically")
    );
}

#[tokio::test]
async fn test_facility_sync_routing() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    // Setup minimal forge env for sync
    std::fs::create_dir_all(temp.path().join("forge/registry")).unwrap();
    std::fs::write(
        temp.path().join("forge/registry/manifest.json"),
        r#"{"project":"T","version":"1","specifications":[]}"#,
    )
    .unwrap();
    std::fs::write(temp.path().join("forge/registry/vision.md"), "# Vision").unwrap();

    let res = call_tool("sync_facility", &json!({}), temp.path(), None, None).await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Registry consistency audit PASSED")
    );
}

#[tokio::test]
async fn test_check_module_health_not_found() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let res = call_tool(
        "verify_module_health",
        &json!({"path": "missing.rs"}),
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
            .contains("File not found")
    );
}

#[tokio::test]
async fn test_system_unknown_tool() {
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
            .contains("Unknown system tool")
    );
}

#[tokio::test]
async fn test_facility_set_phase_no_op() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();

    let res = call_tool(
        "set_facility_phase",
        &json!({"phase": "PLANNING"}),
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
            .contains("automatically")
    );
}

#[tokio::test]
async fn test_check_module_health_success() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let file_path = temp.path().join("test.rs");
    std::fs::write(&file_path, "struct A; enum B { C } fn d() {} impl A {}").unwrap();

    // Setup manifest for limit
    let manifest_dir = temp.path().join("forge/registry");
    std::fs::create_dir_all(&manifest_dir).unwrap();
    let manifest = forge_core::registry::Manifest {
        config: forge_core::registry::FacilityConfig {
            modularity: forge_core::registry::ModularityConfig {
                max_file_lines: 100,
                max_test_file_lines: 100,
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
        "verify_module_health",
        &json!({"path": "test.rs"}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    let output = res["content"][0]["text"].as_str().unwrap();
    assert!(output.contains("\"structs\": 1"));
}

#[tokio::test]
async fn test_pulse_state_tools() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let global_id = "S0001-B001-T1";

    let state = json!({
        "global_id": global_id,
        "state": {
            "context": {
                "failure_count": 0
            }
        }
    });
    let res = call_tool("write_pulse", &state, temp.path(), None, None).await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("patched")
    );

    // Patching: add a step
    let patch = json!({
        "global_id": global_id,
        "state": {
            "context": {
                "completed_steps": ["step1"]
            }
        }
    });
    let res = call_tool("write_pulse", &patch, temp.path(), None, None).await;
    assert!(!res["isError"].as_bool().unwrap());

    // 2. Read pulse state and verify merge
    let res = call_tool(
        "read_pulse",
        &json!({"global_id": global_id}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    let output = res["content"][0]["text"].as_str().unwrap();
    assert!(output.contains("failure_count"));
    assert!(output.contains("step1"));

    // 3. Read missing pulse state
    let res = call_tool(
        "read_pulse",
        &json!({"global_id": "MISSING"}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(res["content"][0]["text"].as_str().unwrap().contains("{}")); // Default TaskPulse serializes to {}

    // 4. Write invalid pulse state format (state should be an object, not a string)
    let res = call_tool(
        "write_pulse",
        &json!({"global_id": global_id, "state": "invalid"}),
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
            .contains("Invalid pulse state format")
    );
}

#[tokio::test]
async fn test_read_findings() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let global_id = "S0001-B001-T1";
    let forge_dir = temp.path().join("forge");
    let task_dir = forge_dir.join("_runtime/tasks").join(global_id);
    std::fs::create_dir_all(&task_dir).unwrap();

    let entry = forge_core::registry::pulse::FindingLogEntry {
        timestamp_secs: 100,
        agent: "SMITH".to_string(),
        entry_type: forge_core::registry::pulse::FindingType::Verdict,
        verdict: Some("PASS".to_string()),
        details: "Test finding".to_string(),
        data: None,
        extra: std::collections::BTreeMap::new(),
    };
    let line = serde_json::to_string(&entry).unwrap() + "\n";
    std::fs::write(task_dir.join("findings.log"), &line).unwrap();

    let res = call_tool(
        "read_findings",
        &json!({"global_id": global_id}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);
    let output = res["content"][0]["text"].as_str().unwrap();
    assert!(output.contains("\"details\": \"Test finding\""));
}

#[tokio::test]
async fn test_read_audit_log() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let forge_dir = temp.path().join("forge");
    let task_audit_dir = forge_dir.join("_runtime/tasks/S0001-B001-T1");
    std::fs::create_dir_all(&task_audit_dir).unwrap();

    let entry = forge_core::pure::audit::AuditEntry {
        timestamp_secs: 100,
        tool: "test_tool".to_string(),
        parameters: json!({}),
        result: json!({}),
        duration_ms: 10,
        global_id: Some("S0001-B001-T1".to_string()),
        requirement_id: Some("RE-01".to_string()),
        caller: Some("SMITH".to_string()),
    };
    let line = serde_json::to_string(&entry).unwrap() + "\n";
    std::fs::write(task_audit_dir.join("audit.log"), &line).unwrap();

    // 1. Read by global_id
    let res = call_tool(
        "read_audit_log",
        &json!({"global_id": "S0001-B001-T1"}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);
    let output = res["content"][0]["text"].as_str().unwrap();
    assert!(output.contains("\"global_id\": \"S0001-B001-T1\""));

    // 2. Read by requirement_id from global log (no global_id provided)
    let global_audit_dir = forge_dir.join("_runtime/audit");
    std::fs::create_dir_all(&global_audit_dir).unwrap();
    std::fs::write(global_audit_dir.join("audit.log"), &line).unwrap();

    let res = call_tool(
        "read_audit_log",
        &json!({"requirement_id": "RE-01"}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    let output = res["content"][0]["text"].as_str().unwrap();
    assert!(output.contains("\"requirement_id\": \"RE-01\""));

    // 3. Read by caller
    let res = call_tool(
        "read_audit_log",
        &json!({"caller": "SMITH"}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    let output = res["content"][0]["text"].as_str().unwrap();
    assert!(output.contains("\"caller\": \"SMITH\""));

    // 4. Read no results
    let res = call_tool(
        "read_audit_log",
        &json!({"global_id": "MISSING"}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert_eq!(res["content"][0]["text"].as_str().unwrap(), "[]");

    // 5. Read all (no filters)
    let res = call_tool("read_audit_log", &json!({}), temp.path(), None, None).await;
    assert!(!res["isError"].as_bool().unwrap());
    let output = res["content"][0]["text"].as_str().unwrap();
    assert!(output.contains("\"global_id\": \"S0001-B001-T1\""));
}

#[tokio::test]
async fn test_read_pulse_state_invalid_json() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let global_id = "S0001-B001-T1";
    let forge_dir = temp.path().join("forge");
    let task_dir = forge_dir.join("_runtime/tasks").join(global_id);
    std::fs::create_dir_all(&task_dir).unwrap();
    std::fs::write(task_dir.join("pulse.json"), "INVALID JSON").unwrap();

    let res = call_tool(
        "read_pulse",
        &json!({"global_id": global_id}),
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
            .contains("Failed to read pulse state")
    );
}

#[tokio::test]
async fn test_write_pulse_state_write_fail() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let global_id = "S0001-B001-T1";

    // Create the directory as a file to trigger error
    let forge_dir = temp.path().join("forge");
    let tasks_dir = forge_dir.join("_runtime/tasks");
    std::fs::create_dir_all(tasks_dir.parent().unwrap()).unwrap();
    std::fs::write(&tasks_dir, "NOT A DIR").unwrap();

    let state = json!({
        "global_id": global_id,
        "state": {
            "context": {
                "failure_count": 0
            }
        }
    });
    let res = call_tool("write_pulse", &state, temp.path(), None, None).await;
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
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let global_id = "S0001-B001-T1";

    let state = json!({
        "global_id": global_id,
        "state": {
            "findings": [{ "details": "f1", "agent": "", "timestamp_secs": 0, "verdict": "SUCCESS" }],
            "memory": [{ "insight": "l1", "agent": "", "timestamp_secs": 0, "category": "technical" }],
            "checkpoints": [{ "description": "cp1", "timestamp_secs": 0, "phase": "IMPLEMENTATION" }]
        }
    });

    let res = call_tool("write_pulse", &state, temp.path(), None, None).await;
    assert!(!res["isError"].as_bool().unwrap());

    // Read it back
    let res = call_tool(
        "read_pulse",
        &json!({"global_id": global_id}),
        temp.path(),
        None,
        None,
    )
    .await;
    let pulse_str = res["content"][0]["text"].as_str().unwrap();
    let pulse: forge_core::registry::TaskPulse = serde_json::from_str(pulse_str).unwrap();

    assert!(pulse.extra.contains_key("findings"));
}

#[tokio::test]
async fn test_read_audit_log_not_exists() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let res = call_tool("read_audit_log", &json!({}), temp.path(), None, None).await;
    assert!(!res["isError"].as_bool().unwrap());
    assert_eq!(res["content"][0]["text"], "[]");
}

#[tokio::test]
async fn test_check_module_health_violation() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let file_path = temp.path().join("test.rs");
    // 5 lines
    std::fs::write(&file_path, "1\n2\n3\n4\n5\n").unwrap();

    // Setup manifest with limit 2
    let manifest_dir = temp.path().join("forge/registry");
    std::fs::create_dir_all(&manifest_dir).unwrap();
    let manifest = forge_core::registry::Manifest {
        config: forge_core::registry::FacilityConfig {
            modularity: forge_core::registry::ModularityConfig {
                max_file_lines: 2,
                max_test_file_lines: 2,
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
        "verify_module_health",
        &json!({"path": "test.rs"}),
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
            .to_lowercase()
            .contains("modularity violation")
    );
}

#[tokio::test]
async fn test_write_pulse_state_no_agent_env() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    // Ensure the env var is NOT set
    unsafe {
        std::env::remove_var("FORGE_AGENT_ROLE");
    }
    let state = json!({
        "global_id": "S0001-B001-T1",
        "state": {
            "context": { "failure_count": 0 }
        }
    });
    let res = call_tool("write_pulse", &state, temp.path(), None, None).await;
    assert!(!res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_read_crisis() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let global_id = "S0001-B001-T1";
    let forge_dir = temp.path().join("forge");
    let task_dir = forge_dir.join("_runtime/tasks").join(global_id);
    std::fs::create_dir_all(&task_dir).unwrap();

    let crisis = forge_core::registry::Crisis {
        global_id: global_id.to_string(),
        ..Default::default()
    };
    std::fs::write(
        task_dir.join("crisis.json"),
        serde_json::to_string(&crisis).unwrap(),
    )
    .unwrap();

    let res = call_tool(
        "read_crisis",
        &json!({"global_id": global_id}),
        temp.path(),
        None,
        None,
    )
    .await;
    if res["isError"].as_bool().unwrap() {
        println!("Error: {}", res["content"][0]["text"]);
    }
    assert!(!res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_write_crisis_success() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let global_id = "S0001-B001-T1";
    let crisis = forge_core::registry::Crisis {
        global_id: global_id.to_string(),
        ..Default::default()
    };

    let res = call_tool(
        "write_crisis",
        &json!({"global_id": global_id, "crisis": crisis}),
        temp.path(),
        None,
        None,
    )
    .await;
    if res["isError"].as_bool().unwrap() {
        println!("Error: {}", res["content"][0]["text"]);
    }
    assert!(!res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("successfully")
    );
}

#[tokio::test]
async fn test_patch_crisis_success() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let global_id = "S0001-B001-T1";

    // Create initial crisis
    let crisis = forge_core::registry::Crisis {
        global_id: global_id.to_string(),
        ..Default::default()
    };
    let forge_dir = temp.path().join("forge");
    let task_dir = forge_dir.join("_runtime/tasks").join(global_id);
    std::fs::create_dir_all(&task_dir).unwrap();
    std::fs::write(
        task_dir.join("crisis.json"),
        serde_json::to_string(&crisis).unwrap(),
    )
    .unwrap();

    let res = call_tool(
        "patch_crisis",
        &json!({"global_id": global_id, "patch": {"status": "STUCK"}}),
        temp.path(),
        None,
        None,
    )
    .await;
    if res["isError"].as_bool().unwrap() {
        println!("Error: {}", res["content"][0]["text"]);
    }
    assert!(!res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("patched")
    );
}

#[tokio::test]
async fn test_patch_pulse_and_crisis_success() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let global_id = "S0001-B001-T1";

    // Pulse
    let mut pulse = forge_core::registry::TaskPulse::default();
    pulse.extra.insert(
        "checkpoints".to_string(),
        json!([{
            "phase": "INITIAL",
            "description": "initial",
            "timestamp_secs": 0
        }]),
    );
    let forge_dir = temp.path().join("forge");
    let task_dir = forge_dir.join("_runtime/tasks").join(global_id);
    std::fs::create_dir_all(&task_dir).unwrap();
    std::fs::write(
        task_dir.join("pulse.json"),
        serde_json::to_string(&pulse).unwrap(),
    )
    .unwrap();

    let res = call_tool(
        "patch_pulse",
        &json!({"global_id": global_id, "patch": {"checkpoints": []}}),
        temp.path(),
        None,
        None,
    )
    .await;
    if res["isError"].as_bool().unwrap() {
        println!("Error: {}", res["content"][0]["text"]);
    }
    assert!(!res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_patch_pulse_rfc6902_success() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let root = temp.path();
    let global_id = "S0001-B001-T1";

    let forge_dir = root.join("forge");
    let task_dir = forge_dir.join("_runtime/tasks").join(global_id);
    std::fs::create_dir_all(&task_dir).unwrap();
    let pulse_path = task_dir.join("pulse.json");
    std::fs::write(&pulse_path, r#"{"context":{"current_phase":"BOOTSTRAPPING","completed_steps":[],"planned_steps":[],"failure_count":0}}"#).unwrap();

    let res = call_tool(
        "patch_pulse",
        &json!({
            "global_id": global_id,
            "patch": [
                { "op": "add", "path": "/context/completed_steps/-", "value": "step1" }
            ]
        }),
        root,
        None,
        None,
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);

    let content = std::fs::read_to_string(&pulse_path).unwrap();
    let updated: serde_json::Value = serde_json::from_str(&content).unwrap();
    assert_eq!(updated["context"]["completed_steps"], json!(["step1"]));
}

#[tokio::test]
async fn test_patch_crisis_rfc6902_success() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let root = temp.path();
    let global_id = "S0001-B001-T1";

    let forge_dir = root.join("forge");
    let task_dir = forge_dir.join("_runtime/tasks").join(global_id);
    std::fs::create_dir_all(&task_dir).unwrap();
    let crisis_path = task_dir.join("crisis.json");
    std::fs::write(&crisis_path, r#"{"global_id":"S0001-B001-T1","status":"READY","title":"T","failure_count":0,"dependency_analysis":{"depends_on":[],"blocks":[]},"error_history":[]}"#).unwrap();

    let res = call_tool(
        "patch_crisis",
        &json!({
            "global_id": global_id,
            "patch": [
                { "op": "replace", "path": "/status", "value": "STUCK" }
            ]
        }),
        root,
        None,
        None,
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);

    let content = std::fs::read_to_string(&crisis_path).unwrap();
    let updated: serde_json::Value = serde_json::from_str(&content).unwrap();
    assert_eq!(updated["status"], "STUCK");
}

#[tokio::test]
async fn test_invalid_json_formats() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();

    // Invalid pulse state (not an object)
    let res = call_tool(
        "write_pulse",
        &json!({"global_id": "G1", "state": "not-an-object"}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());

    // Invalid patch (not a map)
    let res = call_tool(
        "patch_pulse",
        &json!({"global_id": "G1", "patch": "not-a-map"}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());

    // Invalid crisis (not an object)
    let res = call_tool(
        "write_crisis",
        &json!({"global_id": "G1", "crisis": "not-an-object"}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());

    // Invalid crisis patch
    let res = call_tool(
        "patch_crisis",
        &json!({"global_id": "G1", "patch": "not-a-map"}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_patch_pulse_schema_violation() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let root = temp.path();
    let global_id = "S0001-B001-T1";

    // 1. Create pulse JSON
    let forge_dir = root.join("forge");
    let pulse_dir = forge_dir.join("_runtime/pulses");
    std::fs::create_dir_all(&pulse_dir).unwrap();
    let pulse_path = pulse_dir.join(format!("{}.json", global_id));
    std::fs::write(
        &pulse_path,
        r#"{"context":{"current_phase":"BOOTSTRAPPING","failure_count":0}}"#,
    )
    .unwrap();

    // 2. Create schema in forge/assets/schemas/pulse.json
    let schema_dir = root.join("forge/assets/schemas");
    fs::create_dir_all(&schema_dir).unwrap();
    let pulse_schema = json!({
        "type": "object",
        "properties": {
            "context": {
                "type": "object",
                "properties": {
                    "failure_count": { "type": "integer", "minimum": 0 }
                }
            }
        }
    });
    fs::write(schema_dir.join("pulse.json"), pulse_schema.to_string()).unwrap();

    // 3. Attempt invalid patch (failure_count as string)
    let res = call_tool(
        "patch_pulse",
        &json!({
            "global_id": global_id,
            "patch": {"context.failure_count": "many"}
        }),
        root,
        None,
        None,
    )
    .await;

    // 4. Verify failure
    assert!(
        res["isError"].as_bool().unwrap(),
        "Patch should have failed due to schema violation"
    );
    let error_msg = res["content"][0]["text"].as_str().unwrap();
    assert!(
        error_msg.contains("Lax validation failed for pulse"),
        "Error message should contain validation failure: {}",
        error_msg
    );
    assert!(
        error_msg.contains("\"many\" is not of type \"integer\""),
        "Error message should mention the type mismatch: {}",
        error_msg
    );

    // 5. Verify file remains unchanged
    let final_content = std::fs::read_to_string(&pulse_path).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&final_content).unwrap()["context"]["failure_count"],
        0
    );
}

#[tokio::test]
async fn test_patch_crisis_schema_violation() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let root = temp.path();
    let global_id = "S0001-B001-T1";

    // 1. Create crisis JSON
    let forge_dir = root.join("forge");
    let pulse_dir = forge_dir.join("_runtime/pulses");
    std::fs::create_dir_all(&pulse_dir).unwrap();
    let crisis_path = pulse_dir.join(format!("{}-crisis.json", global_id));
    std::fs::write(
        &crisis_path,
        r#"{"global_id":"S0001-B001-T1","status":"READY"}"#,
    )
    .unwrap();

    // 2. Create schema in forge/assets/schemas/crisis.json
    let schema_dir = root.join("forge/assets/schemas");
    fs::create_dir_all(&schema_dir).unwrap();
    let crisis_schema = json!({
        "type": "object",
        "properties": {
            "status": { "type": "string", "enum": ["READY", "STUCK", "DEAD-LETTER"] }
        }
    });
    fs::write(schema_dir.join("crisis.json"), crisis_schema.to_string()).unwrap();

    // 3. Attempt invalid patch (status as integer)
    let res = call_tool(
        "patch_crisis",
        &json!({
            "global_id": global_id,
            "patch": {"status": 999}
        }),
        root,
        None,
        None,
    )
    .await;

    // 4. Verify failure
    assert!(res["isError"].as_bool().unwrap());
    let error_msg = res["content"][0]["text"].as_str().unwrap();
    assert!(error_msg.contains("Lax validation failed for crisis"));
    assert!(error_msg.contains("999 is not of type \"string\""));
}

#[tokio::test]
async fn test_transition_pulse_phase_success() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let root = temp.path();
    let global_id = "S0001-B001-T1";

    // 1. Setup pulse with phase IDLE
    let pulse_dir = root.join("forge/_runtime/tasks").join(global_id);
    fs::create_dir_all(&pulse_dir).unwrap();
    let pulse = json!({
        "context": {
            "phase": "IDLE",
            "failure_count": 0
        }
    });
    fs::write(pulse_dir.join("pulse.json"), pulse.to_string()).unwrap();

    // 2. Call transition_pulse_phase IDLE -> IMPLEMENTATION
    // Foreman is allowed this transition
    let res = call_tool(
        "transition_pulse_phase",
        &json!({
            "global_id": global_id,
            "from_phase": "IDLE",
            "to_phase": "IMPLEMENTATION"
        }),
        root,
        Some(forge_core::pure::task_machine::role::AgentRole::Foreman),
        None,
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap(), "Error: {:?}", res);
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Phase transitioned to IMPLEMENTATION")
    );

    // 3. Verify phase in pulse
    let read_res = call_tool(
        "read_pulse",
        &json!({"global_id": global_id}),
        root,
        None,
        None,
    )
    .await;
    let pulse_str = read_res["content"][0]["text"].as_str().unwrap();
    let updated_pulse: serde_json::Value = serde_json::from_str(pulse_str).unwrap();
    assert_eq!(updated_pulse["context"]["phase"], "IMPLEMENTATION");
}

#[tokio::test]
async fn test_append_finding_success() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let root = temp.path();
    let global_id = "S0001-B001-T1";

    let res = call_tool(
        "append_finding",
        &json!({
            "global_id": global_id,
            "type": "CHECKPOINT",
            "details": "Reached step 1",
            "agent": "SMITH"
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
            .contains("successfully")
    );

    // Verify finding exists
    let findings_res = call_tool(
        "read_findings",
        &json!({"global_id": global_id}),
        root,
        None,
        None,
    )
    .await;
    let findings_str = findings_res["content"][0]["text"].as_str().unwrap();
    assert!(findings_str.contains("Reached step 1"));
}

#[tokio::test]
async fn test_append_audit_success() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let root = temp.path();
    let global_id = "S0001-B001-T1";

    let res = call_tool(
        "append_audit",
        &json!({
            "global_id": global_id,
            "details": "Custom audit entry",
            "agent": "SMITH",
            "type": "SECURITY"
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
            .contains("successfully")
    );
}

#[tokio::test]
async fn test_transition_pulse_phase_error_handling() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let root = temp.path();
    let global_id = "S0001-B001-T1";

    // 1. Missing global_id
    let res = call_tool("transition_pulse_phase", &json!({}), root, None, None).await;
    assert!(res["isError"].as_bool().unwrap());

    // 2. Invalid from_phase
    let res = call_tool(
        "transition_pulse_phase",
        &json!({
            "global_id": global_id,
            "from_phase": "INVALID",
            "to_phase": "IMPLEMENTATION"
        }),
        root,
        None,
        None,
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());

    // 3. Invalid to_phase
    let res = call_tool(
        "transition_pulse_phase",
        &json!({
            "global_id": global_id,
            "from_phase": "IDLE",
            "to_phase": "INVALID"
        }),
        root,
        None,
        None,
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_crisis_tools_error_handling() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let root = temp.path();
    let global_id = "S0001-B001-T1";

    // 1. Read missing crisis (returns default)
    let res = call_tool(
        "read_crisis",
        &json!({"global_id": "MISSING"}),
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
            .contains("MISSING")
    );

    // 2. Write crisis mismatch global_id
    let crisis = forge_core::registry::Crisis {
        global_id: "OTHER".to_string(),
        ..Default::default()
    };
    let res = call_tool(
        "write_crisis",
        &json!({"global_id": global_id, "crisis": crisis}),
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
            .contains("mismatch")
    );

    // 3. Patch missing crisis (auto-vivifies or handles gracefully depending on implementation)
    // Actually patch_crisis uses AtomicTransaction which might fail if file missing and not auto-vivified
    let _res = call_tool(
        "patch_crisis",
        &json!({"global_id": "MISSING", "patch": {"status": "STUCK"}}),
        root,
        None,
        None,
    )
    .await;
    // patch_crisis in crisis.rs calls create_dir_all, so it might succeed if AtomicTransaction handles it
    // but AtomicTransaction::execute_patch usually expects the file to exist or it creates it.
}

#[tokio::test]
async fn test_read_audit_log_filtering() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let root = temp.path();
    let forge_dir = root.join("forge");
    let global_audit_dir = forge_dir.join("_runtime/audit");
    std::fs::create_dir_all(&global_audit_dir).unwrap();

    let entry = forge_core::pure::audit::AuditEntry {
        timestamp_secs: 100,
        tool: "test_tool".to_string(),
        parameters: json!({}),
        result: json!({}),
        duration_ms: 10,
        global_id: Some("S1".to_string()),
        requirement_id: Some("RE-01".to_string()),
        caller: Some("SMITH".to_string()),
    };
    let line = serde_json::to_string(&entry).unwrap() + "\n";
    std::fs::write(global_audit_dir.join("audit.log"), &line).unwrap();

    // Filter by caller
    let res = call_tool(
        "read_audit_log",
        &json!({"caller": "SMITH"}),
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
            .contains("SMITH")
    );

    // Filter by requirement_id
    let res = call_tool(
        "read_audit_log",
        &json!({"requirement_id": "RE-01"}),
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
            .contains("RE-01")
    );

    // Filter by since_secs (Future)
    let res = call_tool(
        "read_audit_log",
        &json!({"since_secs": 2_000_000_000u64}),
        root,
        None,
        None,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert_eq!(res["content"][0]["text"].as_str().unwrap(), "[]");
}

#[tokio::test]
async fn test_append_finding_missing_params() {
    let temp = tempdir().unwrap();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(temp.path())
        .output()
        .unwrap();
    let root = temp.path();

    // Missing type
    let res = call_tool(
        "append_finding",
        &json!({"global_id": "G1", "details": "d"}),
        root,
        None,
        None,
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());

    // Missing details
    let res = call_tool(
        "append_finding",
        &json!({"global_id": "G1", "type": "LESSON"}),
        root,
        None,
        None,
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());

    // Verdict required for type VERDICT
    let res = call_tool(
        "append_finding",
        &json!({"global_id": "G1", "type": "VERDICT", "details": "d"}),
        root,
        None,
        None,
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
}

use crate::rpc::{JsonRpcRequest, process_jsonrpc, resolve_role_and_scope};
use forge_core::audit::AuditLog;
use forge_core::pure::task_machine::role::AgentRole;
use std::sync::atomic::AtomicU32;
use tempfile::tempdir;

#[tokio::test]
async fn test_process_jsonrpc_initialize() {
    let temp = tempdir().unwrap();
    let count = AtomicU32::new(0);
    let req = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: serde_json::json!(1),
        method: "initialize".to_string(),
        params: serde_json::json!({}),
    };
    let res = process_jsonrpc(req, temp.path(), &count, None).await;
    assert_eq!(res.result.unwrap()["serverInfo"]["name"], "furnace");
}

#[tokio::test]
async fn test_process_jsonrpc_tools_list() {
    let temp = tempdir().unwrap();
    let count = AtomicU32::new(0);
    let req = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: serde_json::json!(1),
        method: "tools/list".to_string(),
        params: serde_json::json!({}),
    };
    let res = process_jsonrpc(req, temp.path(), &count, None).await;
    assert!(res.result.unwrap()["tools"].is_array());
}

#[tokio::test]
async fn test_process_jsonrpc_safety_valve() {
    let temp = tempdir().unwrap();
    let count = AtomicU32::new(1000); // At limit
    let req = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: serde_json::json!(1),
        method: "tools/call".to_string(),
        params: serde_json::json!({"name": "test"}),
    };
    let res = process_jsonrpc(req, temp.path(), &count, None).await;
    assert!(res.error.unwrap().message.contains("Safety Valve"));
}

#[tokio::test]
async fn test_process_jsonrpc_tools_call() {
    let temp = tempdir().unwrap();
    let count = AtomicU32::new(0);

    // Setup a dummy manifest for the tool to read
    let manifest_dir = temp.path().join("forge/registry");
    std::fs::create_dir_all(&manifest_dir).unwrap();
    std::fs::write(
        manifest_dir.join("manifest.json"),
        r#"{"project":"T","version":"1","specifications":[]}"#,
    )
    .unwrap();

    let global_id = "S0001-B001-T01".to_string();
    let req = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: serde_json::json!(1),
        method: "tools/call".to_string(),
        params: serde_json::json!({
            "name": "read_manifest",
            "arguments": {}
        }),
    };

    let metadata = Some(crate::state::SessionMetadata {
        role: AgentRole::Governor,
        scope: Some(global_id.clone()),
        transition_call_count: std::sync::Arc::new(AtomicU32::new(0)),
    });

    let res = process_jsonrpc(req, temp.path(), &count, metadata).await;
    let result = res.result.unwrap();
    assert!(!result["isError"].as_bool().unwrap());
    assert!(result["content"][0]["text"].as_str().unwrap().contains('T'));

    // Verify audit entry has the global ID in task-specific log
    let audit = AuditLog::new(temp.path());
    let task_log = audit.task_log_path(&global_id);
    assert!(task_log.exists());
    let content = std::fs::read_to_string(task_log).unwrap();
    let entry: forge_core::pure::audit::AuditEntry = serde_json::from_str(&content).unwrap();
    assert_eq!(entry.global_id, Some(global_id));
}

#[tokio::test]
async fn test_process_jsonrpc_tools_call_env_fallback() {
    let temp = tempdir().unwrap();
    let count = AtomicU32::new(0);

    forge_core::workspace::discovery::PathDiscovery::set_thread_scope(Some("ENV_G1".to_string()));
    forge_core::workspace::discovery::PathDiscovery::set_thread_role(Some("GOVERNOR".to_string()));

    // Setup a dummy manifest for the tool to read
    let manifest_dir = temp.path().join("forge/registry");
    std::fs::create_dir_all(&manifest_dir).unwrap();
    std::fs::write(
        manifest_dir.join("manifest.json"),
        r#"{"project":"T","version":"1","specifications":[]}"#,
    )
    .unwrap();

    let req = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: serde_json::json!(1),
        method: "tools/call".to_string(),
        params: serde_json::json!({
            "name": "read_manifest",
            "arguments": {}
        }),
    };

    let metadata = Some(crate::state::SessionMetadata {
        role: AgentRole::Governor,
        scope: Some("ENV_G1".to_string()),
        transition_call_count: std::sync::Arc::new(AtomicU32::new(0)),
    });

    let res = process_jsonrpc(req, temp.path(), &count, metadata).await;
    assert!(!res.result.unwrap()["isError"].as_bool().unwrap());

    // Verify audit entry has the IDs and caller from env
    let audit = AuditLog::new(temp.path());
    let task_log = audit.task_log_path("ENV_G1");
    assert!(task_log.exists());
    let content = std::fs::read_to_string(task_log).unwrap();
    let entry: forge_core::pure::audit::AuditEntry = serde_json::from_str(&content).unwrap();
    assert_eq!(entry.global_id, Some("ENV_G1".to_string()));
    assert_eq!(entry.agent, Some("GOVERNOR".to_string()));

    forge_core::workspace::discovery::PathDiscovery::set_thread_scope(None);
    forge_core::workspace::discovery::PathDiscovery::set_thread_role(None);
}

#[tokio::test]
async fn test_process_jsonrpc_unknown_method() {
    let temp = tempdir().unwrap();
    let count = AtomicU32::new(0);

    let req = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: serde_json::json!(1),
        method: "unknown_method".to_string(),
        params: serde_json::json!({}),
    };
    let res = process_jsonrpc(req, temp.path(), &count, None).await;
    assert!(res.error.is_some());
    assert_eq!(
        res.error.unwrap().message,
        "Method not found: unknown_method"
    );
}

#[tokio::test]
async fn test_process_jsonrpc_role_denied() {
    let temp = tempdir().unwrap();
    let count = AtomicU32::new(0);

    let req = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: serde_json::json!(1),
        method: "tools/call".to_string(),
        params: serde_json::json!({
            "name": "write_task",
            "arguments": {}
        }),
    };

    let metadata = Some(crate::state::SessionMetadata {
        role: AgentRole::Smith,
        scope: None,
        transition_call_count: std::sync::Arc::new(AtomicU32::new(0)),
    });

    let res = process_jsonrpc(req, temp.path(), &count, metadata).await;
    let result = res.result.unwrap();
    assert!(result["isError"].as_bool().unwrap());
    assert!(
        result["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("ACCESS_DENIED")
    );
    assert!(
        result["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Role SMITH")
    );
}

#[test]
fn test_resolve_role_and_scope() {
    let req = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: serde_json::json!(1),
        method: "tools/call".to_string(),
        params: serde_json::json!({}),
    };

    // 1. Fallback only (Body and Env are ignored now)
    let (role, scope) = resolve_role_and_scope(
        &req,
        None,
        None,
        Some(AgentRole::Foreman),
        Some("FALLBACK_SCOPE".to_string()),
    );
    assert_eq!(role, Some(AgentRole::Foreman));
    assert_eq!(scope, Some("FALLBACK_SCOPE".to_string()));

    // 2. Query parameters priority
    let mut query = std::collections::HashMap::new();
    query.insert("role".to_string(), "INSPECTOR".to_string());
    query.insert("scope".to_string(), "QUERY_SCOPE".to_string());
    let (role, scope) = resolve_role_and_scope(
        &req,
        None,
        Some(&query),
        Some(AgentRole::Foreman),
        Some("FALLBACK_SCOPE".to_string()),
    );
    assert_eq!(role, Some(AgentRole::Inspector));
    assert_eq!(scope, Some("QUERY_SCOPE".to_string()));

    // 3. Headers priority over query parameters
    let mut headers = axum::http::HeaderMap::new();
    headers.insert(
        "x-forge-agent-role",
        axum::http::HeaderValue::from_static("AUDITOR"),
    );
    headers.insert(
        "x-forge-task-scope",
        axum::http::HeaderValue::from_static("HEADER_SCOPE"),
    );
    let (role, scope) = resolve_role_and_scope(
        &req,
        Some(&headers),
        Some(&query),
        Some(AgentRole::Foreman),
        Some("FALLBACK_SCOPE".to_string()),
    );
    assert_eq!(role, Some(AgentRole::Auditor));
    assert_eq!(scope, Some("HEADER_SCOPE".to_string()));
}

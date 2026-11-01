use crate::state::SessionMetadata;
use crate::tool_manager::{call_tool, list_tools};
use forge_core::pure::task_machine::role::AgentRole;
use std::sync::Arc;
use std::sync::atomic::AtomicU32;
use tempfile::tempdir;

#[tokio::test]
async fn test_call_tool_no_role() {
    let temp = tempdir().unwrap();
    let args = serde_json::json!({});
    // read_manifest is permitted for everyone if no role
    let res = call_tool("read_manifest", &args, temp.path(), None).await;
    // It might fail because files don't exist, but it shouldn't be ACCESS_DENIED
    let res_str = serde_json::to_string(&res).unwrap();
    assert!(!res_str.contains("ACCESS_DENIED"));
}

#[tokio::test]
async fn test_call_tool_with_role_permitted() {
    let temp = tempdir().unwrap();
    let args = serde_json::json!({});
    let res = call_tool(
        "read_task_definition",
        &args,
        temp.path(),
        Some(SessionMetadata {
            role: AgentRole::Smith,
            scope: None,
            transition_call_count: Arc::new(AtomicU32::new(0)),
        }),
    )
    .await;
    let res_str = serde_json::to_string(&res).unwrap();
    assert!(!res_str.contains("ACCESS_DENIED"));
}

#[tokio::test]
async fn test_call_tool_with_role_denied() {
    let temp = tempdir().unwrap();
    let args = serde_json::json!({});
    let res = call_tool(
        "patch_manifest",
        &args,
        temp.path(),
        Some(SessionMetadata {
            role: AgentRole::Smith,
            scope: None,
            transition_call_count: Arc::new(AtomicU32::new(0)),
        }),
    )
    .await;
    let res_str = serde_json::to_string(&res).unwrap();
    assert!(res_str.contains("ACCESS_DENIED"));
    assert!(res_str.contains("Role SMITH is not permitted to use tool 'patch_manifest'"));
}

#[tokio::test]
async fn test_call_tool_scope_violation() {
    let temp = tempdir().unwrap();
    let args = serde_json::json!({
        "specification_id": "S0014",
        "blueprint_id": "B014",
        "task_id": "T09",
        "from_status": "READY",
        "to_status": "IN_PROGRESS",
        "role": "FOREMAN"
    });
    let scope = Some("S0003-B001-T07".to_string());
    let res = call_tool(
        "transition_task",
        &args,
        temp.path(),
        Some(SessionMetadata {
            role: AgentRole::Planner,
            scope,
            transition_call_count: Arc::new(AtomicU32::new(0)),
        }),
    )
    .await;
    let res_str = serde_json::to_string(&res).unwrap();
    assert!(res_str.contains("SCOPE_VIOLATION"));
    assert!(res_str.contains("Agent scoped to S0003-B001-T07 cannot modify S0014-B014-T09"));
}

#[tokio::test]
async fn test_call_tool_scope_permitted() {
    let temp = tempdir().unwrap();
    let args = serde_json::json!({
        "specification_id": "S0003",
        "blueprint_id": "B001",
        "task_id": "T07"
    });
    let scope = Some("S0003-B001-T07".to_string());
    // Setup dummy file to avoid "File not found" error during call_tool
    let task_dir = temp
        .path()
        .join("forge/registry/specifications/S0003/blueprints/B001/tasks");
    std::fs::create_dir_all(&task_dir).unwrap();
    std::fs::write(task_dir.join("T07.md"), "# T07").unwrap();

    let res = call_tool(
        "read_task_definition",
        &args,
        temp.path(),
        Some(SessionMetadata {
            role: AgentRole::Foreman,
            scope,
            transition_call_count: Arc::new(AtomicU32::new(0)),
        }),
    )
    .await;
    let res_str = serde_json::to_string(&res).unwrap();
    assert!(!res_str.contains("SCOPE_VIOLATION"));
}

#[tokio::test]
async fn test_call_tool_governor_scope_bypass() {
    let temp = tempdir().unwrap();
    let args = serde_json::json!({
        "specification_id": "S0014",
        "blueprint_id": "B014",
        "task_id": "T09",
        "from_status": "READY",
        "to_status": "IN_PROGRESS"
    });
    let scope = Some("S0003-B001-T07".to_string());

    // Setup dummy file
    let task_dir = temp
        .path()
        .join("forge/registry/specifications/S0014/blueprints/B014/tasks");
    std::fs::create_dir_all(&task_dir).unwrap();
    std::fs::write(task_dir.join("T09.md"), "# T09\nStatus: READY").unwrap();

    let res = call_tool(
        "transition_task",
        &args,
        temp.path(),
        Some(SessionMetadata {
            role: AgentRole::Governor,
            scope,
            transition_call_count: Arc::new(AtomicU32::new(0)),
        }),
    )
    .await;
    let res_str = serde_json::to_string(&res).unwrap();
    assert!(!res_str.contains("SCOPE_VIOLATION"));
}

#[tokio::test]
async fn test_call_tool_transition_task_scope_violation() {
    let temp = tempdir().unwrap();
    let args = serde_json::json!({
        "specification_id": "S0014",
        "blueprint_id": "B014",
        "task_id": "T09",
        "from_status": "READY",
        "to_status": "IN_PROGRESS"
    });
    let scope = Some("S0003-B001-T07".to_string());

    let res = call_tool(
        "transition_task",
        &args,
        temp.path(),
        Some(SessionMetadata {
            role: AgentRole::Foreman,
            scope,
            transition_call_count: Arc::new(AtomicU32::new(0)),
        }),
    )
    .await;
    let res_str = serde_json::to_string(&res).unwrap();
    assert!(res_str.contains("SCOPE_VIOLATION"));
}

#[tokio::test]
async fn test_call_tool_patch_pulse_scope_violation() {
    let temp = tempdir().unwrap();
    let args = serde_json::json!({
        "specification_id": "S0014",
        "blueprint_id": "B014",
        "task_id": "T09",
        "patch": {"context": {"failure_count": 1}}
    });
    let scope = Some("S0003-B001-T07".to_string());

    let res = call_tool(
        "patch_pulse",
        &args,
        temp.path(),
        Some(SessionMetadata {
            role: AgentRole::Smith,
            scope,
            transition_call_count: Arc::new(AtomicU32::new(0)),
        }),
    )
    .await;
    let res_str = serde_json::to_string(&res).unwrap();
    assert!(res_str.contains("SCOPE_VIOLATION"));
}

#[tokio::test]
async fn test_call_tool_append_finding_scope_violation() {
    let temp = tempdir().unwrap();
    let args = serde_json::json!({
        "specification_id": "S0014",
        "blueprint_id": "B014",
        "task_id": "T09",
        "agent": "INSPECTOR",
        "type": "CHECKPOINT",
        "details": "test"
    });
    let scope = Some("S0003-B001-T07".to_string());

    let res = call_tool(
        "append_finding",
        &args,
        temp.path(),
        Some(SessionMetadata {
            role: AgentRole::Inspector,
            scope,
            transition_call_count: Arc::new(AtomicU32::new(0)),
        }),
    )
    .await;
    let res_str = serde_json::to_string(&res).unwrap();
    assert!(res_str.contains("SCOPE_VIOLATION"));
}

#[tokio::test]
async fn test_call_tool_patch_crisis_scope_violation() {
    let temp = tempdir().unwrap();
    let args = serde_json::json!({
        "specification_id": "S0014",
        "blueprint_id": "B014",
        "task_id": "T09",
        "patch": {"status": "STUCK"}
    });
    let scope = Some("S0003-B001-T07".to_string());

    let res = call_tool(
        "patch_crisis",
        &args,
        temp.path(),
        Some(SessionMetadata {
            role: AgentRole::Foreman,
            scope,
            transition_call_count: Arc::new(AtomicU32::new(0)),
        }),
    )
    .await;
    let res_str = serde_json::to_string(&res).unwrap();
    assert!(
        res_str.contains("SCOPE_VIOLATION"),
        "patch_crisis should be scope-gated"
    );
}

#[tokio::test]
async fn test_call_tool_write_task_role_restriction() {
    let temp = tempdir().unwrap();
    let args = serde_json::json!({
        "specification_id": "S1",
        "blueprint_id": "B1",
        "task_id": "T1",
        "task": {"id": "T1"}
    });

    // Smith should be denied
    let res = call_tool(
        "write_task_definition",
        &args,
        temp.path(),
        Some(SessionMetadata {
            role: AgentRole::Smith,
            scope: None,
            transition_call_count: Arc::new(AtomicU32::new(0)),
        }),
    )
    .await;
    let res_str = serde_json::to_string(&res).unwrap();
    assert!(res_str.contains("ACCESS_DENIED"));
}

#[tokio::test]
async fn test_call_tool_patch_task_role_restriction() {
    let temp = tempdir().unwrap();
    let args = serde_json::json!({
        "specification_id": "S1",
        "blueprint_id": "B1",
        "task_id": "T1",
        "patch": {"title": "New"}
    });

    // Foreman should be denied
    let res = call_tool(
        "patch_task",
        &args,
        temp.path(),
        Some(SessionMetadata {
            role: AgentRole::Foreman,
            scope: None,
            transition_call_count: Arc::new(AtomicU32::new(0)),
        }),
    )
    .await;
    let res_str = serde_json::to_string(&res).unwrap();
    assert!(res_str.contains("ACCESS_DENIED"));
}

#[tokio::test]
async fn test_call_tool_write_task_scope_permitted_for_planner() {
    let temp = tempdir().unwrap();
    let args = serde_json::json!({
        "specification_id": "S0014",
        "blueprint_id": "B014",
        "task_id": "T09",
        "task": {"id": "T09"}
    });
    let scope = Some("S0003-B001-T07".to_string());

    let res = call_tool(
        "write_task_definition",
        &args,
        temp.path(),
        Some(SessionMetadata {
            role: AgentRole::Planner,
            scope,
            transition_call_count: Arc::new(AtomicU32::new(0)),
        }),
    )
    .await;
    let res_str = serde_json::to_string(&res).unwrap();
    assert!(!res_str.contains("SCOPE_VIOLATION"));
}

#[tokio::test]
async fn test_call_tool_transition_limit() {
    let temp = tempfile::tempdir().unwrap();

    // Setup minimal pulse so transition_pulse_phase succeeds
    let tasks_dir = temp.path().join("forge/_runtime/tasks/S0003-B001-T07");
    std::fs::create_dir_all(&tasks_dir).unwrap();
    std::fs::write(
        tasks_dir.join("pulse.json"),
        r#"{"context": {"phase": "IDLE"}}"#,
    )
    .unwrap();

    let args = serde_json::json!({
        "specification_id": "S0003",
        "blueprint_id": "B001",
        "task_id": "T07",
        "from_phase": "IDLE",
        "to_phase": "IMPLEMENTATION"
    });

    let metadata = SessionMetadata {
        role: AgentRole::Foreman,
        scope: Some("S0003-B001-T07".to_string()),
        transition_call_count: Arc::new(AtomicU32::new(0)),
    };

    // First call should succeed (logic AND RBAC)
    let res1 = call_tool(
        "transition_pulse_phase",
        &args,
        temp.path(),
        Some(metadata.clone()),
    )
    .await;
    let res1_str = serde_json::to_string(&res1).unwrap();
    assert!(
        !res1_str.contains("FURNACE_ERROR"),
        "First call failed: {res1_str}"
    );
    assert!(!res1_str.contains("ACCESS_DENIED"));
    assert_eq!(res1["isError"], false);

    // Second call should fail with ACCESS_DENIED due to transition limit
    let res2 = call_tool(
        "transition_pulse_phase",
        &args,
        temp.path(),
        Some(metadata.clone()),
    )
    .await;
    let res2_str = serde_json::to_string(&res2).unwrap();
    assert!(res2_str.contains("ACCESS_DENIED"));
    assert!(res2_str.contains("has already performed a transition in this pulse"));

    // Third call to a non-transition mutating tool should also fail due to post-transition lock
    let args_finding = serde_json::json!({
        "specification_id": "S0003",
        "blueprint_id": "B001",
        "task_id": "T07",
        "type": "VERDICT",
        "verdict": "PASS",
        "details": "Test finding"
    });
    let res3 = call_tool("append_finding", &args_finding, temp.path(), Some(metadata)).await;
    let res3_str = serde_json::to_string(&res3).unwrap();
    assert!(res3_str.contains("ACCESS_DENIED"));
    assert!(res3_str.contains("has already passed the baton"));
    assert!(res3_str.contains("READ-ONLY state"));
}

#[test]
fn test_list_tools_filtering() {
    // No role: all tools
    let all_tools = list_tools(None);
    let all_count = all_tools["tools"].as_array().unwrap().len();

    // Smith role: should be fewer
    let smith_tools = list_tools(Some(AgentRole::Smith));
    let smith_count = smith_tools["tools"].as_array().unwrap().len();

    assert!(smith_count < all_count);

    // Verify patch_manifest is NOT in Smith's list
    let has_patch_manifest = smith_tools["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["name"] == "patch_manifest");
    assert!(!has_patch_manifest);

    // Verify read_task_definition IS in Smith's list
    let has_read_task = smith_tools["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["name"] == "read_task_definition");
    assert!(has_read_task);
}

mod when_calling_tools_with_deprecated_parameters {
    use super::*;

    #[tokio::test]
    async fn should_reject_missing_parameters_when_only_legacy_arguments_passed() {
        let temp = tempdir().unwrap();
        let args = serde_json::json!({
            "global_id": "S0001-B001-T01"
        });
        let res = call_tool("read_pulse", &args, temp.path(), None).await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Missing specification_id")
        );
    }
}

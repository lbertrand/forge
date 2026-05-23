use crate::tool_manager::{call_tool, list_tools};
use serde_json::json;
use std::sync::Mutex;
use tempfile::tempdir;

static TEST_MUTEX: Mutex<()> = Mutex::new(());

#[tokio::test]
async fn test_list_tools() {
    let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    let tools = list_tools(None);
    assert!(tools["tools"].is_array());
    let tool_list = tools["tools"].as_array().unwrap();
    assert!(tool_list.len() > 10);

    // Verify presence of mandatory tools from each category
    let names: Vec<&str> = tool_list
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();

    assert!(names.contains(&"read_task_definition"));
    assert!(names.contains(&"write_pulse"));
    assert!(names.contains(&"verify_ears"));
    assert!(names.contains(&"add_worktree"));
    assert!(names.contains(&"verify_module_health"));
    assert!(names.contains(&"read_audit_log"));
}

#[tokio::test]
async fn test_unknown_tool() {
    {
        let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    }
    let temp = tempdir().unwrap();
    let res = call_tool("unknown", &json!({}), temp.path(), None, None).await;
    assert!(res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_module_health_tool() {
    {
        let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    }
    let temp = tempdir().unwrap();
    let file_path = temp.path().join("test.rs");
    std::fs::write(&file_path, "fn main() {}\nstruct Test {}").unwrap();

    let res = call_tool(
        "verify_module_health",
        &json!({"path": "test.rs"}),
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
            .contains("line_count\": 2")
    );
}

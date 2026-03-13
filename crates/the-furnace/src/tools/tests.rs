use crate::tool_manager::{call_tool, list_tools};
use serde_json::json;
use std::sync::Mutex;
use tempfile::tempdir;

static TEST_MUTEX: Mutex<()> = Mutex::new(());

#[tokio::test]
async fn test_list_tools() {
    let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    let tools = list_tools();
    assert!(tools["tools"].is_array());
    assert!(tools["tools"].as_array().unwrap().len() > 10);
}

#[tokio::test]
async fn test_unknown_tool() {
    {
        let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    }
    let temp = tempdir().unwrap();
    let res = call_tool("unknown", &json!({}), temp.path()).await;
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
        "check_module_health",
        &json!({"path": "test.rs"}),
        temp.path(),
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

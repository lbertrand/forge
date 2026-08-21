use crate::tool_manager::{call_tool, list_tools};
use serde_json::json;
use std::sync::Mutex;
use tempfile::tempdir;

static TEST_MUTEX: Mutex<()> = Mutex::new(());

mod when_listing_available_tools {
    use super::*;

    #[tokio::test]
    async fn should_return_all_mandatory_tools_across_categories() {
        let _guard = TEST_MUTEX
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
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
        assert!(names.contains(&"patch_pulse"));
        assert!(names.contains(&"verify_ears"));
        assert!(names.contains(&"add_worktree"));
        assert!(names.contains(&"verify_modularity"));
        assert!(names.contains(&"read_audit_log"));
    }
}

mod when_calling_unknown_tools {
    use super::*;

    #[tokio::test]
    async fn should_return_error_response() {
        {
            let _guard = TEST_MUTEX
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        let temp = tempdir().unwrap();
        let res = call_tool("unknown", &json!({}), temp.path(), None).await;
        assert!(res["isError"].as_bool().unwrap());
    }
}

mod when_verifying_modularity {
    use super::*;

    #[tokio::test]
    async fn should_successfully_analyze_rust_source_files() {
        {
            let _guard = TEST_MUTEX
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        let temp = tempdir().unwrap();
        let file_path = temp.path().join("test.rs");
        std::fs::write(&file_path, "fn main() {}\nstruct Test {}").unwrap();

        let res = call_tool(
            "verify_modularity",
            &json!({"path": "test.rs"}),
            temp.path(),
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
}

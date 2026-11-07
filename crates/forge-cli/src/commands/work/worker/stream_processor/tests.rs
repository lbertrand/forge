use super::*;

struct TestContextFixture {
    critical_error: Option<String>,
    last_line: Option<String>,
    text_buffer: String,
}

impl TestContextFixture {
    fn new() -> Self {
        Self {
            critical_error: None,
            last_line: None,
            text_buffer: String::new(),
        }
    }

    fn as_context<'a>(&'a mut self, agent_tag: &'a str, global_id: &'a str) -> StreamContext<'a> {
        StreamContext {
            agent_tag,
            global_id,
            critical_error: &mut self.critical_error,
            last_line: &mut self.last_line,
            text_buffer: &mut self.text_buffer,
        }
    }
}

mod when_normalizing_paths {
    use super::*;

    #[test]
    fn should_strip_runtime_workspace_prefix() {
        let path = "/Users/l.bertrand/dev/personal/forge/forge/_runtime/workspaces/S0024-B001-T01/crates/forge-cli/src/lib.rs";
        assert_eq!(
            format_workspace_path(path, "S0024-B001-T01"),
            "crates/forge-cli/src/lib.rs"
        );
    }

    #[test]
    fn should_strip_workspaces_prefix() {
        let path = "/Users/someone/workspaces/S0024-B001-T01/crates/forge-core/src/pure.rs";
        assert_eq!(
            format_workspace_path(path, "S0024-B001-T01"),
            "crates/forge-core/src/pure.rs"
        );
    }

    #[test]
    fn should_preserve_already_relative_path() {
        assert_eq!(
            format_workspace_path("crates/forge-cli/src/lib.rs", "S0024-B001-T01"),
            "crates/forge-cli/src/lib.rs"
        );
    }

    #[test]
    fn should_strip_dot_slash_prefix() {
        assert_eq!(
            format_workspace_path("./crates/forge-cli/src/lib.rs", "S0024-B001-T01"),
            "crates/forge-cli/src/lib.rs"
        );
    }

    #[test]
    fn should_not_strip_path_with_workspaces_as_substring_of_folder_name() {
        // Negative test: my_workspaces is not a segment boundary match
        let path = "/Users/u/my_workspaces/repo/src/lib.rs";
        assert_eq!(
            format_workspace_path(path, "S0024-B001-T01"),
            "/Users/u/my_workspaces/repo/src/lib.rs"
        );
    }

    #[test]
    fn should_prefer_runtime_workspace_even_when_earlier_workspaces_in_path() {
        // Counter-example test: path contains workspaces/ earlier in directory tree
        let path = "/home/u/workspaces/proj/forge/_runtime/workspaces/S0024-B001-T01/crates/x.rs";
        assert_eq!(format_workspace_path(path, "S0024-B001-T01"), "crates/x.rs");
    }

    #[test]
    fn should_preserve_workspace_path_belonging_to_another_task() {
        // Negative test: path targets a different workspace than the current global_id
        let path = "/Users/u/forge/_runtime/workspaces/S9999-B999-T99/crates/other.rs";
        assert_eq!(
            format_workspace_path(path, "S0024-B001-T01"),
            "/Users/u/forge/_runtime/workspaces/S9999-B999-T99/crates/other.rs"
        );
    }

    #[test]
    fn should_handle_empty_path() {
        assert_eq!(format_workspace_path("", "S0024-B001-T01"), "");
    }

    #[test]
    fn should_handle_empty_global_id() {
        let path = "/Users/u/forge/_runtime/workspaces/S0024-B001-T01/crates/other.rs";
        assert_eq!(format_workspace_path(path, ""), path);
    }
}

mod when_read_file {
    use super::*;

    #[test]
    fn should_format_read_file_with_relative_path() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","step_type":"tool","tool_name":"read_file","tool_info":{"name":"read_file","parameters":{"Path":"crates/forge-cli/src/lib.rs"}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("🔍 Read: crates/forge-cli/src/lib.rs")
        );
    }

    #[test]
    fn should_format_read_file_with_line_range_bounds() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":2,"state":"ACTIVE","step_type":"tool","tool_name":"read_file","tool_info":{"name":"read_file","parameters":{"Path":"/Users/someone/forge/_runtime/workspaces/S0024-B001-T01/crates/forge-cli/src/lib.rs","StartLine":25,"EndLine":60}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("🔍 Read: crates/forge-cli/src/lib.rs (L25-60)")
        );
    }

    #[test]
    fn should_format_read_file_with_string_line_numbers() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":3,"state":"ACTIVE","step_type":"tool","tool_name":"read_file","tool_info":{"name":"read_file","parameters":{"Path":"crates/forge-cli/src/lib.rs","StartLine":"10","EndLine":"20"}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("🔍 Read: crates/forge-cli/src/lib.rs (L10-20)")
        );
    }

    #[test]
    fn should_format_read_file_with_start_line_only() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":4,"state":"ACTIVE","step_type":"tool","tool_name":"read_file","tool_info":{"name":"read_file","parameters":{"Path":"crates/forge-cli/src/lib.rs","StartLine":15}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("🔍 Read: crates/forge-cli/src/lib.rs (L15)")
        );
    }

    #[test]
    fn should_format_read_file_with_end_line_only() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":5,"state":"ACTIVE","step_type":"tool","tool_name":"read_file","tool_info":{"name":"read_file","parameters":{"Path":"crates/forge-cli/src/lib.rs","EndLine":30}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("🔍 Read: crates/forge-cli/src/lib.rs (L1-30)")
        );
    }

    #[test]
    fn should_format_read_file_with_step_output_in_system_generated() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":6,"state":"ACTIVE","step_type":"tool","tool_name":"read_file","tool_info":{"name":"read_file","parameters":{"Path":".system_generated/steps/14/output.txt"}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(ctx.last_line.as_deref(), Some("🔍 Read Output: step 14"));
    }

    #[test]
    fn should_format_view_file_with_step_output_in_system_generated() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":7,"state":"ACTIVE","step_type":"tool","tool_name":"view_file","tool_info":{"name":"view_file","parameters":{"AbsolutePath":"/Users/someone/forge/_runtime/workspaces/S0024-B001-T01/.system_generated/steps/42/output.txt"}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(ctx.last_line.as_deref(), Some("🔍 Read Output: step 42"));
    }

    #[test]
    fn should_not_treat_arbitrary_output_txt_as_step_output() {
        // Negative test: fixtures/steps/golden/output.txt is NOT in .system_generated
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":8,"state":"ACTIVE","step_type":"tool","tool_name":"read_file","tool_info":{"name":"read_file","parameters":{"Path":"tests/fixtures/steps/golden/output.txt"}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("🔍 Read: tests/fixtures/steps/golden/output.txt")
        );
    }

    #[test]
    fn should_not_treat_build_steps_output_txt_as_step_output() {
        // Negative test: build_steps/a/b/output.txt is not in .system_generated/steps/<step>
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":9,"state":"ACTIVE","step_type":"tool","tool_name":"read_file","tool_info":{"name":"read_file","parameters":{"Path":"build_steps/a/b/output.txt"}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("🔍 Read: build_steps/a/b/output.txt")
        );
    }

    #[test]
    fn should_handle_missing_path_param() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":10,"state":"ACTIVE","step_type":"tool","tool_name":"read_file","tool_info":{"name":"read_file","parameters":{}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(ctx.last_line.as_deref(), Some("🔍 Read: "));
    }

    #[test]
    fn should_ignore_target_key_if_path_missing() {
        // Negative test: Target snippet must not be treated as path
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":11,"state":"ACTIVE","step_type":"tool","tool_name":"read_file","tool_info":{"name":"read_file","parameters":{"Target":"fn foo() {}"}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(ctx.last_line.as_deref(), Some("🔍 Read: "));
    }
}

mod when_write_file {
    use super::*;

    #[test]
    fn should_format_write_file_with_workspace_path() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","step_type":"tool","tool_name":"write_file","tool_info":{"name":"write_file","parameters":{"Path":"/Users/someone/forge/_runtime/workspaces/S0024-B001-T01/crates/forge-cli/src/main.rs"}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("✎ Write: crates/forge-cli/src/main.rs")
        );
    }

    #[test]
    fn should_format_write_file_with_boolean_append_true() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":2,"state":"ACTIVE","step_type":"tool","tool_name":"write_file","tool_info":{"name":"write_file","parameters":{"Path":"crates/forge-cli/src/main.rs","Append":true}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("✎ Append: crates/forge-cli/src/main.rs")
        );
    }

    #[test]
    fn should_format_write_file_with_string_append_true() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":3,"state":"ACTIVE","step_type":"tool","tool_name":"write_file","tool_info":{"name":"write_file","parameters":{"Path":"crates/forge-cli/src/main.rs","Append":"true"}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("✎ Append: crates/forge-cli/src/main.rs")
        );
    }

    #[test]
    fn should_format_write_file_with_append_false() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":4,"state":"ACTIVE","step_type":"tool","tool_name":"write_file","tool_info":{"name":"write_file","parameters":{"Path":"crates/forge-cli/src/main.rs","Append":false}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("✎ Write: crates/forge-cli/src/main.rs")
        );
    }

    #[test]
    fn should_format_legacy_write_to_file() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":5,"state":"ACTIVE","step_type":"tool","tool_name":"write_to_file","tool_info":{"name":"write_to_file","parameters":{"TargetFile":"crates/forge-core/src/lib.rs"}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("✎ Write: crates/forge-core/src/lib.rs")
        );
    }

    #[test]
    fn should_handle_missing_path_param() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":6,"state":"ACTIVE","step_type":"tool","tool_name":"write_file","tool_info":{"name":"write_file","parameters":{}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(ctx.last_line.as_deref(), Some("✎ Write: "));
    }
}

mod when_edit_file {
    use super::*;

    #[test]
    fn should_format_edit_file_with_workspace_path() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","step_type":"tool","tool_name":"edit_file","tool_info":{"name":"edit_file","parameters":{"Path":"/Users/someone/workspaces/S0024-B001-T01/crates/forge-core/src/pure.rs"}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("✎ Edit: crates/forge-core/src/pure.rs")
        );
    }

    #[test]
    fn should_format_legacy_replace_file_content() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":2,"state":"ACTIVE","step_type":"tool","tool_name":"replace_file_content","tool_info":{"name":"replace_file_content","parameters":{"TargetFile":"crates/forge-cli/src/main.rs"}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("✎ Edit: crates/forge-cli/src/main.rs")
        );
    }

    #[test]
    fn should_not_use_target_replacement_key_as_path() {
        // Negative test: Target replacement snippet must not be treated as path
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":3,"state":"ACTIVE","step_type":"tool","tool_name":"edit_file","tool_info":{"name":"edit_file","parameters":{"Target":"pub fn old_code() {}\n","Replacement":"pub fn new_code() {}\n"}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(ctx.last_line.as_deref(), Some("✎ Edit: "));
    }

    #[test]
    fn should_handle_missing_path_param() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":4,"state":"ACTIVE","step_type":"tool","tool_name":"edit_file","tool_info":{"name":"edit_file","parameters":{}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(ctx.last_line.as_deref(), Some("✎ Edit: "));
    }
}

mod when_tool_errors {
    use super::*;

    #[test]
    fn should_format_tool_error_with_tool_name_and_message() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":1,"state":"ERROR","step_type":"tool","tool_name":"manage_task","error":{"message":"task not running"}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("⚠ Tool Failed (manage_task): task not running")
        );
    }

    #[test]
    fn should_format_tool_error_without_tool_name() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":2,"state":"ERROR","step_type":"tool","error":{"message":"unknown error"}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("⚠ Tool Failed: unknown error")
        );
    }

    #[test]
    fn should_format_tool_error_with_empty_tool_name() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":3,"state":"ERROR","step_type":"tool","tool_name":"","error":{"message":"generic error"}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("⚠ Tool Failed: generic error")
        );
    }

    #[test]
    fn should_extract_error_from_error_object_with_error_key() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":4,"state":"ERROR","step_type":"tool","tool_name":"run_command","error":{"error":"command timed out"}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("⚠ Tool Failed (run_command): command timed out")
        );
    }

    #[test]
    fn should_extract_error_from_error_string() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":5,"state":"ERROR","step_type":"tool","tool_name":"edit_file","error":"file not found"}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("⚠ Tool Failed (edit_file): file not found")
        );
    }

    #[test]
    fn should_extract_error_from_tool_info_output() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":6,"state":"ERROR","step_type":"tool","tool_name":"run_command","tool_info":{"output":"Encountered error in step execution: process crashed"}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("⚠ Tool Failed (run_command): process crashed")
        );
    }

    #[test]
    fn should_extract_error_from_tool_info_output_without_prefix() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":6,"state":"ERROR","step_type":"tool","tool_name":"run_command","tool_info":{"output":"Direct raw failure"}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("⚠ Tool Failed (run_command): Direct raw failure")
        );
    }

    #[test]
    fn should_extract_error_from_tool_response_string() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":7,"state":"ERROR","step_type":"tool","tool_name":"run_command","tool_response":"exit code 1"}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("⚠ Tool Failed (run_command): exit code 1")
        );
    }

    #[test]
    fn should_fallback_when_tool_response_string_is_empty() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":7,"state":"ERROR","step_type":"tool","tool_name":"run_command","tool_response":""}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("⚠ Tool Failed (run_command): Tool execution failed")
        );
    }

    #[test]
    fn should_extract_error_from_tool_response_error_key() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":8,"state":"ERROR","step_type":"tool","tool_name":"api_call","tool_response":{"error":"unauthorized"}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("⚠ Tool Failed (api_call): unauthorized")
        );
    }

    #[test]
    fn should_extract_error_from_tool_response_message_key() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":9,"state":"ERROR","step_type":"tool","tool_name":"api_call","tool_response":{"message":"rate limit"}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("⚠ Tool Failed (api_call): rate limit")
        );
    }

    #[test]
    fn should_extract_error_from_tool_response_content_array() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":10,"state":"ERROR","step_type":"tool","tool_name":"mcp_tool","tool_response":{"content":[{"type":"text","text":"server unreachable"}]}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("⚠ Tool Failed (mcp_tool): server unreachable")
        );
    }

    #[test]
    fn should_skip_empty_text_items_in_tool_response_content() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":10,"state":"ERROR","step_type":"tool","tool_name":"mcp_tool","tool_response":{"content":[{"type":"text","text":"  "},{"type":"text","text":"recovered error"}]}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("⚠ Tool Failed (mcp_tool): recovered error")
        );
    }

    #[test]
    fn should_truncate_error_messages_exceeding_120_chars() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let long_error = "a".repeat(150);
        let line = format!(
            r#"{{"event":"step_update","step_update":{{"step_index":11,"state":"ERROR","step_type":"tool","tool_name":"edit_file","error":"{long_error}"}}}}"#
        );
        let handled = process_stream_line(&line, &mut None, &mut ctx);
        assert!(handled);
        let expected_prefix = "a".repeat(120);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some(format!("⚠ Tool Failed (edit_file): {expected_prefix}...").as_str())
        );
    }

    #[test]
    fn should_fallback_to_default_when_error_payload_is_malformed() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":11,"state":"ERROR","step_type":"tool","tool_name":"bad_tool","error":{}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("⚠ Tool Failed (bad_tool): Tool execution failed")
        );
    }
}

mod when_handling_other_stream_events {
    use super::*;

    #[test]
    fn should_parse_init_event() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("CHIEF", "S0001-B001-T01");

        let line = r#"{"event":"init","conversation_id":"abc-123","init":{}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("Session initialized (Conversation: abc-123)")
        );
    }

    #[test]
    fn should_parse_step_update_run_command() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0001-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":2,"state":"ACTIVE","step_type":"tool","tool_name":"run_command","tool_info":{"name":"run_command","parameters":{"CommandLine":"cargo test"}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(ctx.last_line.as_deref(), Some("$ cargo test"));
    }

    #[test]
    fn should_parse_furnace_mcp_tool_call() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("CHIEF", "S0001-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":3,"state":"ACTIVE","step_type":"tool","tool_name":"call_mcp_tool","tool_info":{"name":"call_mcp_tool","parameters":{"ServerName":"furnace","ToolName":"transition_task","Arguments":{"from_status":"REVIEW","to_status":"PROPOSED","to_phase":"PROPOSED"}}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("⚡ State Transition: REVIEW -> PROPOSED (Phase: PROPOSED)")
        );
    }

    #[test]
    fn should_format_eager_mcp_tool_call() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("CHIEF", "S0001-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":4,"state":"ACTIVE","step_type":"tool","tool_name":"mcp_furnace_transition_task","tool_info":{"name":"mcp_furnace_transition_task","parameters":{"from_status":"REVIEW","to_status":"PROPOSED"}}}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("⚡ State Transition: REVIEW -> PROPOSED")
        );
    }

    #[test]
    fn should_buffer_text_deltas_until_newline() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("CHIEF", "S0001-B001-T01");

        let chunk1 = r#"{"event":"step_update","step_update":{"step_index":24,"state":"ACTIVE","step_type":"agent_response","text_delta":"The interactive DOM tests h"}}"#;
        process_stream_line(chunk1, &mut None, &mut ctx);
        assert_eq!(ctx.last_line.as_deref(), None);
        assert_eq!(ctx.text_buffer.as_str(), "The interactive DOM tests h");

        let chunk2 = r#"{"event":"step_update","step_update":{"step_index":24,"state":"ACTIVE","step_type":"agent_response","text_delta":"ave been verified.\nTrailing part"}}"#;
        process_stream_line(chunk2, &mut None, &mut ctx);
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("The interactive DOM tests have been verified.")
        );
        assert_eq!(ctx.text_buffer.as_str(), "Trailing part");

        let chunk3 = r#"{"event":"step_update","step_update":{"step_index":24,"state":"DONE","step_type":"agent_response"}}"#;
        process_stream_line(chunk3, &mut None, &mut ctx);
        assert_eq!(ctx.last_line.as_deref(), Some("Trailing part"));
        assert!(ctx.text_buffer.is_empty());
    }

    #[test]
    fn should_parse_result_error() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0001-B001-T01");

        let line = r#"{"event":"result","result":{"status":"ERROR","error":"Quota exceeded: 429","duration_seconds":1.2}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(ctx.critical_error.as_deref(), Some("Quota exceeded: 429"));
        assert_eq!(
            ctx.last_line.as_deref(),
            Some("❌ Engine Error: Quota exceeded: 429")
        );
    }

    #[test]
    fn should_return_false_for_non_json_lines() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0001-B001-T01");

        let line = "Some random unformatted stdout line";
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(!handled);
    }

    #[test]
    fn should_write_raw_lines_to_log_file_when_provided() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0001-B001-T01");

        let temp_dir = tempfile::tempdir().unwrap();
        let log_path = temp_dir.path().join("audit.log");
        let mut log_file = Some(std::fs::File::create(&log_path).unwrap());

        let line = r#"{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","step_type":"tool","tool_name":"read_file","tool_info":{"name":"read_file","parameters":{"Path":"src/lib.rs"}}}}"#;
        let handled = process_stream_line(line, &mut log_file, &mut ctx);
        assert!(handled);
        drop(log_file);

        let content = std::fs::read_to_string(&log_path).unwrap();
        assert!(content.contains("read_file"));
    }

    #[test]
    fn should_handle_empty_stream_line() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0001-B001-T01");

        let handled = process_stream_line("   ", &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(ctx.last_line.as_deref(), None);
    }

    #[test]
    fn should_suppress_consecutive_duplicate_lines() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0001-B001-T01");

        let line = r#"{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","step_type":"tool","tool_name":"read_file","tool_info":{"name":"read_file","parameters":{"Path":"src/lib.rs"}}}}"#;
        process_stream_line(line, &mut None, &mut ctx);
        assert_eq!(ctx.last_line.as_deref(), Some("🔍 Read: src/lib.rs"));

        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(ctx.last_line.as_deref(), Some("🔍 Read: src/lib.rs"));
    }

    #[test]
    fn should_flush_buffer_on_completed_state_for_other_step_types() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0001-B001-T01");

        ctx.text_buffer.push_str("Buffered text");
        let line = r#"{"event":"step_update","step_update":{"step_index":5,"state":"COMPLETED","step_type":"custom_step"}}"#;
        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(ctx.last_line.as_deref(), Some("Buffered text"));
        assert!(ctx.text_buffer.is_empty());
    }

    #[test]
    fn should_verify_complete_closed_loop_synthetic_stream_sequence() {
        let mut fixture = TestContextFixture::new();
        let mut ctx = fixture.as_context("SMITH", "S0024-B001-T03");

        let events = [
            // 1. Session Init
            r#"{"event":"init","conversation_id":"conv-test-123"}"#,
            // 2. Read File
            r#"{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","step_type":"tool","tool_name":"read_file","tool_info":{"parameters":{"Path":"crates/forge-cli/src/main.rs","StartLine":10,"EndLine":25}}}}"#,
            // 3. Edit File
            r#"{"event":"step_update","step_update":{"step_index":2,"state":"ACTIVE","step_type":"tool","tool_name":"edit_file","tool_info":{"parameters":{"Path":"crates/forge-cli/src/main.rs"}}}}"#,
            // 4. Furnace Write Task Definition
            r#"{"event":"step_update","step_update":{"step_index":3,"state":"ACTIVE","step_type":"tool","tool_name":"call_mcp_tool","tool_info":{"parameters":{"ServerName":"furnace","ToolName":"write_task_definition","Arguments":{"specification_id":"S0024","blueprint_id":"B001","task_id":"T03"}}}}}"#,
            // 5. Furnace Verify EARS
            r#"{"event":"step_update","step_update":{"step_index":4,"state":"ACTIVE","step_type":"tool","tool_name":"call_mcp_tool","tool_info":{"parameters":{"ServerName":"furnace","ToolName":"verify_ears","Arguments":{"specification_id":"S0024","blueprint_id":"B001","task_id":"T01"}}}}}"#,
            // 6. Native Grep Search with Path
            r#"{"event":"step_update","step_update":{"step_index":5,"state":"ACTIVE","step_type":"tool","tool_name":"grep_search","tool_info":{"parameters":{"Query":"status","SearchPath":"crates/frontend"}}}}"#,
            // 7. Tool Error Event
            r#"{"event":"step_update","step_update":{"step_index":6,"state":"ERROR","step_type":"tool","tool_name":"run_command","error":{"message":"process returned exit code 101"}}}"#,
            // 8. Agent response text stream
            r#"{"event":"step_update","step_update":{"step_index":7,"state":"ACTIVE","step_type":"agent_response","text_delta":"Completed verification pulse successfully.\n"}}"#,
            // 9. Result completion
            r#"{"event":"result","result":{"status":"SUCCESS","duration_seconds":3.5}}"#,
        ];

        let mut captured_lines = Vec::new();
        for event_line in events {
            let handled = process_stream_line(event_line, &mut None, &mut ctx);
            assert!(handled, "Stream line failed to parse: {event_line}");
            if let Some(l) = ctx.last_line.as_deref()
                && captured_lines.last().map(|s: &String| s.as_str()) != Some(l)
            {
                captured_lines.push(l.to_string());
            }
        }

        assert_eq!(
            captured_lines,
            vec![
                "Session initialized (Conversation: conv-test-123)",
                "🔍 Read: crates/forge-cli/src/main.rs (L10-25)",
                "✎ Edit: crates/forge-cli/src/main.rs",
                "📖 Write Task: S0024-B001-T03",
                "🛡 Verify EARS: S0024-B001-T01",
                "🔍 Grep: \"status\" in crates/frontend",
                "⚠ Tool Failed (run_command): process returned exit code 101",
                "Completed verification pulse successfully."
            ]
        );
        assert_eq!(*ctx.critical_error, None);
    }
}

mod when_formatting_mcp_tools {
    use super::*;

    #[test]
    fn should_format_call_mcp_tool_without_params() {
        assert_eq!(
            format_tool_call("call_mcp_tool", None, "S0001-B001-T01"),
            "⚡ Tool: call_mcp_tool"
        );
    }

    #[test]
    fn should_format_external_mcp_tool_call() {
        let params = serde_json::json!({
            "ServerName": "other_server",
            "ToolName": "do_something",
            "Arguments": {}
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "⚡ MCP (other_server): do_something"
        );
    }
}

mod when_formatting_furnace_tools {
    use super::*;

    #[test]
    fn should_format_transition_pulse_phase_with_from_and_to() {
        let params = serde_json::json!({
            "from_phase": "IMPLEMENTATION",
            "to_phase": "INSPECTION_PENDING"
        });
        assert_eq!(
            format_tool_call("transition_pulse_phase", Some(&params), "S0001-B001-T01"),
            "⚡ Phase Transition: IMPLEMENTATION -> INSPECTION_PENDING"
        );
    }

    #[test]
    fn should_format_transition_pulse_phase_with_to_only() {
        let params = serde_json::json!({
            "to_phase": "INSPECTION_PENDING"
        });
        assert_eq!(
            format_tool_call("transition_pulse_phase", Some(&params), "S0001-B001-T01"),
            "⚡ Phase Transition: -> INSPECTION_PENDING"
        );
    }

    #[test]
    fn should_format_append_finding_with_verdict() {
        let params = serde_json::json!({
            "verdict": "PASS"
        });
        assert_eq!(
            format_tool_call("append_finding", Some(&params), "S0001-B001-T01"),
            "📋 Verdict Recorded: PASS"
        );
    }

    #[test]
    fn should_format_append_finding_without_verdict() {
        let params = serde_json::json!({
            "type": "CHECKPOINT"
        });
        assert_eq!(
            format_tool_call("append_finding", Some(&params), "S0001-B001-T01"),
            "📋 CHECKPOINT Recorded"
        );
    }

    #[test]
    fn should_format_furnace_industrial_merge() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "industrial_merge",
            "Arguments": {
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01"
            }
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "🔀 Merge: S0001-B001-T01"
        );
    }

    #[test]
    fn should_format_furnace_industrial_merge_without_args() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "industrial_merge",
            "Arguments": {}
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "🔀 Merge"
        );
    }

    #[test]
    fn should_format_furnace_read_pulse() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "read_pulse"
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "📊 Read Pulse"
        );
    }

    #[test]
    fn should_format_furnace_write_task_definition() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "write_task_definition",
            "Arguments": {
                "specification_id": "S0024",
                "blueprint_id": "B001",
                "task_id": "T03"
            }
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "📖 Write Task: S0024-B001-T03"
        );
    }

    #[test]
    fn should_format_furnace_write_task_definition_empty() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "write_task_definition",
            "Arguments": {}
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "📖 Write Task"
        );
    }

    #[test]
    fn should_format_furnace_read_task_definition() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "read_task_definition",
            "Arguments": {"task_id": "T01"}
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "📖 Read Task: T01"
        );
    }

    #[test]
    fn should_format_furnace_read_task_definition_with_composed_id() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "read_task_definition",
            "Arguments": {
                "specification_id": "S0024",
                "blueprint_id": "B001",
                "task_id": "T03"
            }
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "📖 Read Task: S0024-B001-T03"
        );
    }

    #[test]
    fn should_format_furnace_read_task_definition_empty() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "read_task_definition",
            "Arguments": {}
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "📖 Read Task"
        );
    }

    #[test]
    fn should_format_furnace_read_specification() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "read_specification",
            "Arguments": {"specification_id": "S0001"}
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "📖 Read Specification: S0001"
        );
    }

    #[test]
    fn should_format_furnace_write_specification() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "write_specification",
            "Arguments": {"specification_id": "S0024"}
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "📖 Write Specification: S0024"
        );
    }

    #[test]
    fn should_format_furnace_write_specification_empty() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "write_specification",
            "Arguments": {}
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "📖 Write Specification"
        );
    }

    #[test]
    fn should_format_furnace_read_specification_empty() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "read_specification",
            "Arguments": {}
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "📖 Read Specification"
        );
    }

    #[test]
    fn should_format_furnace_read_blueprint() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "read_blueprint",
            "Arguments": {"blueprint_id": "B001"}
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "📖 Read Blueprint: B001"
        );
    }

    #[test]
    fn should_format_furnace_read_blueprint_with_composed_id() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "read_blueprint",
            "Arguments": {
                "specification_id": "S0024",
                "blueprint_id": "B001"
            }
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "📖 Read Blueprint: S0024-B001"
        );
    }

    #[test]
    fn should_format_furnace_write_blueprint() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "write_blueprint",
            "Arguments": {
                "specification_id": "S0024",
                "blueprint_id": "B001"
            }
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "📖 Write Blueprint: S0024-B001"
        );
    }

    #[test]
    fn should_format_furnace_write_blueprint_empty() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "write_blueprint",
            "Arguments": {}
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "📖 Write Blueprint"
        );
    }

    #[test]
    fn should_cover_all_extract_composed_id_combinations() {
        // (true, true, true): spec, bp, and task
        let params_all = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "read_task_definition",
            "Arguments": {
                "specification_id": "S0024",
                "blueprint_id": "B001",
                "task_id": "T03"
            }
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params_all), "S0001-B001-T01"),
            "📖 Read Task: S0024-B001-T03"
        );

        // (true, false, true): spec and task
        let params_spec_task = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "read_task_definition",
            "Arguments": {"specification_id": "S0024", "task_id": "T03"}
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params_spec_task), "S0001-B001-T01"),
            "📖 Read Task: S0024-T03"
        );

        // (false, true, true): bp and task
        let params_bp_task = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "read_task_definition",
            "Arguments": {"blueprint_id": "B001", "task_id": "T03"}
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params_bp_task), "S0001-B001-T01"),
            "📖 Read Task: B001-T03"
        );
    }

    #[test]
    fn should_format_furnace_read_blueprint_empty() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "read_blueprint",
            "Arguments": {}
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "📖 Read Blueprint"
        );
    }

    #[test]
    fn should_format_furnace_read_findings() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "read_findings"
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "🔍 Read Findings"
        );
    }

    #[test]
    fn should_format_furnace_read_audit_log() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "read_audit_log"
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "🔍 Read Audit Log"
        );
    }

    #[test]
    fn should_format_furnace_read_gates() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "read_gates"
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "🔍 Read Gates"
        );
    }

    #[test]
    fn should_format_furnace_read_manifest() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "read_manifest"
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "🔍 Read Manifest"
        );
    }

    #[test]
    fn should_format_furnace_patch_pulse() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "patch_pulse"
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "📝 Patch Pulse"
        );
    }

    #[test]
    fn should_format_furnace_patch_crisis() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "patch_crisis"
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "🚨 Patch Crisis"
        );
    }

    #[test]
    fn should_format_furnace_verify_coverage_with_path() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "verify_coverage",
            "Arguments": {"path": "crates/lib.rs"}
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "🛡 Verify Coverage: lib.rs"
        );
    }

    #[test]
    fn should_format_furnace_verify_coverage_empty() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "verify_coverage",
            "Arguments": {}
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "🛡 Verify Coverage"
        );
    }

    #[test]
    fn should_format_furnace_verify_modularity_with_path() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "verify_modularity",
            "Arguments": {"path": "crates/core.rs"}
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "🛡 Verify Modularity: core.rs"
        );
    }

    #[test]
    fn should_format_furnace_verify_modularity_empty() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "verify_modularity",
            "Arguments": {}
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "🛡 Verify Modularity"
        );
    }

    #[test]
    fn should_format_furnace_verify_purity() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "verify_purity"
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "🛡 Verify Purity"
        );
    }

    #[test]
    fn should_format_furnace_verify_ears() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "verify_ears"
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "🛡 Verify EARS"
        );
    }

    #[test]
    fn should_format_furnace_verify_ears_with_composed_id() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "verify_ears",
            "Arguments": {
                "specification_id": "S0024",
                "blueprint_id": "B001",
                "task_id": "T01"
            }
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "🛡 Verify EARS: S0024-B001-T01"
        );
    }

    #[test]
    fn should_format_furnace_verify_ears_with_path_and_precedence() {
        // Path fallback with filename
        let params_path = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "verify_ears",
            "Arguments": {
                "path": "specs/S0024.md"
            }
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params_path), "S0001-B001-T01"),
            "🛡 Verify EARS: S0024.md"
        );

        // Path fallback with empty path
        let params_empty_path = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "verify_ears",
            "Arguments": {
                "path": ""
            }
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params_empty_path), "S0001-B001-T01"),
            "🛡 Verify EARS"
        );

        // ID-over-path precedence
        let params_both = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "verify_ears",
            "Arguments": {
                "specification_id": "S0024",
                "path": "specs/S0024.md"
            }
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params_both), "S0001-B001-T01"),
            "🛡 Verify EARS: S0024"
        );
    }

    #[test]
    fn should_format_furnace_verify_bdd() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "verify_bdd"
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "🛡 Verify BDD"
        );
    }

    #[test]
    fn should_format_furnace_verify_bdd_with_composed_id() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "verify_bdd",
            "Arguments": {
                "specification_id": "S0024",
                "blueprint_id": "B001",
                "task_id": "T02"
            }
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "🛡 Verify BDD: S0024-B001-T02"
        );
    }

    #[test]
    fn should_format_furnace_verify_bdd_with_path_and_precedence() {
        // Path fallback with filename
        let params_path = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "verify_bdd",
            "Arguments": {
                "path": "specs/S0024.md"
            }
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params_path), "S0001-B001-T01"),
            "🛡 Verify BDD: S0024.md"
        );

        // Path fallback with empty path
        let params_empty_path = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "verify_bdd",
            "Arguments": {
                "path": ""
            }
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params_empty_path), "S0001-B001-T01"),
            "🛡 Verify BDD"
        );

        // ID-over-path precedence
        let params_both = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "verify_bdd",
            "Arguments": {
                "specification_id": "S0024",
                "path": "specs/S0024.md"
            }
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params_both), "S0001-B001-T01"),
            "🛡 Verify BDD: S0024"
        );
    }

    #[test]
    fn should_format_furnace_verify_mutation() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "verify_mutation"
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "🛡 Verify Mutation"
        );
    }

    #[test]
    fn should_format_furnace_run_quality_gates() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "run_quality_gates"
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "🛡 Run Quality Gates"
        );
    }

    #[test]
    fn should_format_furnace_append_audit() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "append_audit"
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "📝 Furnace Audit Logged"
        );
    }

    #[test]
    fn should_format_furnace_unknown_tool() {
        let params = serde_json::json!({
            "ServerName": "furnace",
            "ToolName": "custom_action"
        });
        assert_eq!(
            format_tool_call("call_mcp_tool", Some(&params), "S0001-B001-T01"),
            "⚡ Furnace: custom_action"
        );
    }

    #[test]
    fn should_export_and_call_format_mcp_tool_call_directly() {
        let args = serde_json::json!({
            "specification_id": "S0024",
            "blueprint_id": "B001",
            "task_id": "T03"
        });
        assert_eq!(
            format_mcp_tool_call("furnace", "write_task_definition", Some(&args)),
            "📖 Write Task: S0024-B001-T03"
        );
    }
}

mod when_formatting_native_auxiliary_tools {
    use super::*;

    #[test]
    fn should_format_run_command_short() {
        let params = serde_json::json!({"CommandLine": "cargo check"});
        assert_eq!(
            format_tool_call("run_command", Some(&params), "S0001-B001-T01"),
            "$ cargo check"
        );
    }

    #[test]
    fn should_format_run_command_long_truncated() {
        let long_cmd = "a".repeat(100);
        let params = serde_json::json!({"CommandLine": long_cmd});
        let expected_prefix = "a".repeat(80);
        assert_eq!(
            format_tool_call("run_command", Some(&params), "S0001-B001-T01"),
            format!("$ {expected_prefix}...")
        );
    }

    #[test]
    fn should_format_list_dir() {
        let params = serde_json::json!({"DirectoryPath": "foo/bar/baz"});
        assert_eq!(
            format_tool_call("list_dir", Some(&params), "S0001-B001-T01"),
            "🔍 List: baz"
        );
    }

    #[test]
    fn should_format_grep_search() {
        let params = serde_json::json!({"Query": "hello world"});
        assert_eq!(
            format_tool_call("grep_search", Some(&params), "S0001-B001-T01"),
            "🔍 Grep: hello world"
        );
    }

    #[test]
    fn should_format_grep_search_with_path() {
        let params = serde_json::json!({
            "Query": "status",
            "SearchPath": "/Users/l.bertrand/dev/personal/forge/forge/_runtime/workspaces/S0024-B001-T03/crates/frontend"
        });
        assert_eq!(
            format_tool_call("grep_search", Some(&params), "S0024-B001-T03"),
            "🔍 Grep: \"status\" in crates/frontend"
        );
    }

    #[test]
    fn should_format_grep_search_fallback_keys() {
        // query lowercase, Path uppercase
        let query_with_uppercase_path_params =
            serde_json::json!({"query": "target", "Path": "crates/core"});
        assert_eq!(
            format_tool_call(
                "grep_search",
                Some(&query_with_uppercase_path_params),
                "S0024-B001-T03"
            ),
            "🔍 Grep: \"target\" in crates/core"
        );

        // path lowercase
        let query_with_lowercase_path_params =
            serde_json::json!({"query": "target", "path": "crates/core"});
        assert_eq!(
            format_tool_call(
                "grep_search",
                Some(&query_with_lowercase_path_params),
                "S0024-B001-T03"
            ),
            "🔍 Grep: \"target\" in crates/core"
        );

        // directory key
        let query_with_directory_params =
            serde_json::json!({"query": "target", "directory": "crates/core"});
        assert_eq!(
            format_tool_call(
                "grep_search",
                Some(&query_with_directory_params),
                "S0024-B001-T03"
            ),
            "🔍 Grep: \"target\" in crates/core"
        );

        // empty query and no path
        let empty_params = serde_json::json!({});
        assert_eq!(
            format_tool_call("grep_search", Some(&empty_params), "S0024-B001-T03"),
            "🔍 Grep: "
        );
    }

    #[test]
    fn should_format_find_by_name() {
        let params = serde_json::json!({"Pattern": "*.rs"});
        assert_eq!(
            format_tool_call("find_by_name", Some(&params), "S0001-B001-T01"),
            "🔍 Find: *.rs"
        );
    }

    #[test]
    fn should_format_find_by_name_with_path() {
        let params = serde_json::json!({
            "Pattern": "*.rs",
            "Path": "crates/forge-cli"
        });
        assert_eq!(
            format_tool_call("find_by_name", Some(&params), "S0024-B001-T03"),
            "🔍 Find: \"*.rs\" in crates/forge-cli"
        );
    }

    #[test]
    fn should_format_find_by_name_fallback_keys() {
        // pattern lowercase, SearchPath
        let pattern_with_search_path_params =
            serde_json::json!({"pattern": "*.toml", "SearchPath": "crates/core"});
        assert_eq!(
            format_tool_call(
                "find_by_name",
                Some(&pattern_with_search_path_params),
                "S0024-B001-T03"
            ),
            "🔍 Find: \"*.toml\" in crates/core"
        );

        // path lowercase
        let pattern_with_lowercase_path_params =
            serde_json::json!({"pattern": "*.toml", "path": "crates/core"});
        assert_eq!(
            format_tool_call(
                "find_by_name",
                Some(&pattern_with_lowercase_path_params),
                "S0024-B001-T03"
            ),
            "🔍 Find: \"*.toml\" in crates/core"
        );

        // directory
        let pattern_with_directory_params =
            serde_json::json!({"pattern": "*.toml", "directory": "crates/core"});
        assert_eq!(
            format_tool_call(
                "find_by_name",
                Some(&pattern_with_directory_params),
                "S0024-B001-T03"
            ),
            "🔍 Find: \"*.toml\" in crates/core"
        );

        // DirectoryPath
        let pattern_with_directory_path_params =
            serde_json::json!({"pattern": "*.toml", "DirectoryPath": "crates/core"});
        assert_eq!(
            format_tool_call(
                "find_by_name",
                Some(&pattern_with_directory_path_params),
                "S0024-B001-T03"
            ),
            "🔍 Find: \"*.toml\" in crates/core"
        );

        // empty pattern and no path
        let empty_params = serde_json::json!({});
        assert_eq!(
            format_tool_call("find_by_name", Some(&empty_params), "S0024-B001-T03"),
            "🔍 Find: "
        );
    }

    #[test]
    fn should_format_manage_task_with_id() {
        let params = serde_json::json!({"Action": "kill", "TaskId": "task-1"});
        assert_eq!(
            format_tool_call("manage_task", Some(&params), "S0001-B001-T01"),
            "⚙ Task Manager: kill (task-1)"
        );
    }

    #[test]
    fn should_format_manage_task_without_id() {
        let params = serde_json::json!({"Action": "list"});
        assert_eq!(
            format_tool_call("manage_task", Some(&params), "S0001-B001-T01"),
            "⚙ Task Manager: list"
        );
    }

    #[test]
    fn should_format_schedule_short_prompt() {
        let params = serde_json::json!({"Prompt": "run test"});
        assert_eq!(
            format_tool_call("schedule", Some(&params), "S0001-B001-T01"),
            "⏱ Schedule: run test"
        );
    }

    #[test]
    fn should_format_schedule_long_prompt() {
        let params = serde_json::json!({"Prompt": "a".repeat(80)});
        assert!(format_tool_call("schedule", Some(&params), "S0001-B001-T01").ends_with("..."));
    }

    #[test]
    fn should_format_schedule_empty_prompt() {
        let params = serde_json::json!({});
        assert_eq!(
            format_tool_call("schedule", Some(&params), "S0001-B001-T01"),
            "⏱ Schedule Timer"
        );
    }

    #[test]
    fn should_format_send_message() {
        let params = serde_json::json!({"Recipient": "foreman"});
        assert_eq!(
            format_tool_call("send_message", Some(&params), "S0001-B001-T01"),
            "✉ Message: -> foreman"
        );
    }

    #[test]
    fn should_format_invoke_subagent() {
        assert_eq!(
            format_tool_call("invoke_subagent", None, "S0001-B001-T01"),
            "🤖 Subagent Invoked"
        );
    }

    #[test]
    fn should_format_unknown_tool() {
        assert_eq!(
            format_tool_call("unknown_tool", None, "S0001-B001-T01"),
            "● Tool: unknown_tool"
        );
    }
}

mod when_formatting_terminal_markdown {
    use super::*;

    #[test]
    fn should_format_markdown_headings() {
        console::set_colors_enabled(false);
        let formatted = format_terminal_markdown("#### Defects Addressed", "S0007-B001-T05");
        let plain = console::strip_ansi_codes(&formatted);
        assert_eq!(plain, "── Defects Addressed ──");
    }

    #[test]
    fn should_format_bullet_lists_and_bold() {
        console::set_colors_enabled(false);
        let formatted = format_terminal_markdown("- **ROLE**: INSPECTOR", "S0007-B001-T05");
        let plain = console::strip_ansi_codes(&formatted);
        assert_eq!(plain, "• ROLE: INSPECTOR");
    }

    #[test]
    fn should_format_file_links_with_line_numbers() {
        console::set_colors_enabled(false);
        let line = "Extracted [`apply_episode_watch_toggle`](file:///Users/l.bertrand/dev/personal/tellywatch/forge/_runtime/workspaces/S0007-B001-T05/crates/frontend/src/pages/show_detail.rs#L95-L113) as public function.";
        let formatted = format_terminal_markdown(line, "S0007-B001-T05");
        let plain = console::strip_ansi_codes(&formatted);
        assert_eq!(
            plain,
            "Extracted apply_episode_watch_toggle (show_detail.rs:95-113) as public function."
        );
    }

    #[test]
    fn should_format_file_links_where_label_matches_file() {
        console::set_colors_enabled(false);
        let line = "In [`show_detail.rs`](file:///Users/l.bertrand/dev/personal/tellywatch/forge/_runtime/workspaces/S0007-B001-T05/crates/frontend/src/pages/show_detail.rs#L95-L113):";
        let formatted = format_terminal_markdown(line, "S0007-B001-T05");
        let plain = console::strip_ansi_codes(&formatted);
        assert_eq!(plain, "In show_detail.rs:95-113:");
    }

    #[test]
    fn should_format_file_links_without_line_numbers() {
        console::set_colors_enabled(false);
        let line = "Functions extracted to [`show_detail.rs`](file:///Users/l.bertrand/dev/personal/tellywatch/forge/_runtime/workspaces/S0007-B001-T05/crates/frontend/src/pages/show_detail.rs).";
        let formatted = format_terminal_markdown(line, "S0007-B001-T05");
        let plain = console::strip_ansi_codes(&formatted);
        assert_eq!(plain, "Functions extracted to show_detail.rs.");
    }

    #[test]
    fn should_preserve_nested_indentation() {
        console::set_colors_enabled(false);
        let line =
            "  - In [`show_detail.rs`](file:///path/to/workspaces/S0007-B001-T05/show_detail.rs):";
        let formatted = format_terminal_markdown(line, "S0007-B001-T05");
        let plain = console::strip_ansi_codes(&formatted);
        assert_eq!(plain, "  - In show_detail.rs:");
    }

    #[test]
    fn should_handle_http_links() {
        console::set_colors_enabled(false);
        let line = "See [Documentation](https://example.com/docs)";
        let formatted = format_terminal_markdown(line, "S0007-B001-T05");
        let plain = console::strip_ansi_codes(&formatted);
        assert_eq!(plain, "See Documentation (https://example.com/docs)");
    }

    #[test]
    fn should_handle_multiple_links_on_one_line() {
        console::set_colors_enabled(false);
        let line = "Tested ([`show_detail.rs`](file:///path/to/workspaces/S0007-B001-T05/show_detail.rs), [`show_detail_hero_tests.rs`](file:///path/to/workspaces/S0007-B001-T05/show_detail_hero_tests.rs)):";
        let formatted = format_terminal_markdown(line, "S0007-B001-T05");
        let plain = console::strip_ansi_codes(&formatted);
        assert_eq!(plain, "Tested (show_detail.rs, show_detail_hero_tests.rs):");
    }

    #[test]
    fn should_format_blockquotes() {
        console::set_colors_enabled(false);
        let line = "> **Verdict:** PROPOSED (PASS)";
        let formatted = format_terminal_markdown(line, "S0007-B001-T05");
        let plain = console::strip_ansi_codes(&formatted);
        assert_eq!(plain, "│ Verdict: PROPOSED (PASS)");
    }

    #[test]
    fn should_format_task_checkboxes() {
        console::set_colors_enabled(false);
        let checked = format_terminal_markdown("- [x] TDD cycle completed", "S0007-B001-T05");
        let unchecked = format_terminal_markdown("- [ ] Pending review", "S0007-B001-T05");
        assert_eq!(console::strip_ansi_codes(&checked), "✓ TDD cycle completed");
        assert_eq!(console::strip_ansi_codes(&unchecked), "◻ Pending review");
    }

    #[test]
    fn should_format_horizontal_dividers() {
        console::set_colors_enabled(false);
        let cases = [
            "---",
            "----",
            "--------------------------------------------------",
            "***",
            "___",
        ];
        for line in cases {
            let formatted = format_terminal_markdown(line, "S0007-B001-T05");
            assert_eq!(formatted, "────────────────────────────────────────");
        }
    }

    #[test]
    fn should_suppress_code_fences() {
        let fence1 = format_terminal_markdown("```", "S0007-B001-T05");
        let fence2 = format_terminal_markdown("```rust", "S0007-B001-T05");
        let fence3 = format_terminal_markdown("~~~", "S0007-B001-T05");
        let fence4 = format_terminal_markdown("~~~typescript", "S0007-B001-T05");
        assert_eq!(fence1, "");
        assert_eq!(fence2, "");
        assert_eq!(fence3, "");
        assert_eq!(fence4, "");
    }

    #[test]
    fn should_format_table_delimiters() {
        console::set_colors_enabled(false);
        let delim1 = "|---|---|---|---|";
        let formatted1 = format_terminal_markdown(delim1, "S0007-B001-T05");
        let plain1 = console::strip_ansi_codes(&formatted1);
        assert_eq!(plain1, "├───┼───┼───┼───┤");

        let delim2 = "|:---|:---:|---:|";
        let formatted2 = format_terminal_markdown(delim2, "S0007-B001-T05");
        let plain2 = console::strip_ansi_codes(&formatted2);
        assert_eq!(plain2, "├────┼─────┼────┤");
    }

    #[test]
    fn should_format_table_rows_with_links_and_bold() {
        console::set_colors_enabled(false);
        let row1 = "| Agent | Status | Timestamp | Fresh? |";
        let formatted1 = format_terminal_markdown(row1, "S0007-B001-T05");
        let plain1 = console::strip_ansi_codes(&formatted1);
        assert_eq!(plain1, "│ Agent │ Status │ Timestamp │ Fresh? │");

        let row2 = "| [`lib.rs`](file:///Users/l.bertrand/dev/personal/tellywatch/forge/_runtime/workspaces/S0007-B001-T05/crates/frontend/src/lib.rs) | 1 | 500 | ✅ |";
        let formatted2 = format_terminal_markdown(row2, "S0007-B001-T05");
        let plain2 = console::strip_ansi_codes(&formatted2);
        assert_eq!(plain2, "│ lib.rs │ 1 │ 500 │ ✅ │");
    }

    #[test]
    fn should_format_github_alert_callouts() {
        console::set_colors_enabled(false);
        let cases = [
            ("> [!NOTE]", "│ ℹ Note"),
            ("> [!TIP]", "│ 💡 Tip"),
            ("> [!IMPORTANT]", "│ ❗ Important"),
            ("> [!WARNING]", "│ ⚠️  Warning"),
            ("> [!CAUTION]", "│ 🛑 Caution"),
            ("> [!WARNING] MCP Incident", "│ ⚠️  Warning MCP Incident"),
        ];
        for (input, expected) in cases {
            let formatted = format_terminal_markdown(input, "S0007-B001-T05");
            let plain = console::strip_ansi_codes(&formatted);
            assert_eq!(plain, expected);
        }
    }

    #[test]
    fn should_format_various_checkboxes_and_bullets() {
        console::set_colors_enabled(false);
        let c1 = format_terminal_markdown("- [X] Capital checked", "S0007-B001-T05");
        let c2 = format_terminal_markdown("* [x] Asterisk checked", "S0007-B001-T05");
        let c3 = format_terminal_markdown("* [ ] Asterisk unchecked", "S0007-B001-T05");
        let c4 = format_terminal_markdown("+ Plus item", "S0007-B001-T05");
        assert_eq!(console::strip_ansi_codes(&c1), "✓ Capital checked");
        assert_eq!(console::strip_ansi_codes(&c2), "✓ Asterisk checked");
        assert_eq!(console::strip_ansi_codes(&c3), "◻ Asterisk unchecked");
        assert_eq!(console::strip_ansi_codes(&c4), "• Plus item");
    }

    #[test]
    fn should_simplify_url_used_as_label() {
        console::set_colors_enabled(false);
        let line = "See [file:///path/to/workspaces/S0007-B001-T05/show_detail.rs](file:///path/to/workspaces/S0007-B001-T05/show_detail.rs)";
        let formatted = format_terminal_markdown(line, "S0007-B001-T05");
        assert_eq!(console::strip_ansi_codes(&formatted), "See show_detail.rs");
    }
}

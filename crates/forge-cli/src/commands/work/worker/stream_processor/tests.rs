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
            format_workspace_path(path, Some("S0024-B001-T01")),
            "crates/forge-cli/src/lib.rs"
        );
    }

    #[test]
    fn should_strip_workspaces_prefix() {
        let path = "/Users/someone/workspaces/S0024-B001-T01/crates/forge-core/src/pure.rs";
        assert_eq!(
            format_workspace_path(path, Some("S0024-B001-T01")),
            "crates/forge-core/src/pure.rs"
        );
    }

    #[test]
    fn should_preserve_already_relative_path() {
        assert_eq!(
            format_workspace_path("crates/forge-cli/src/lib.rs", Some("S0024-B001-T01")),
            "crates/forge-cli/src/lib.rs"
        );
    }

    #[test]
    fn should_strip_dot_slash_prefix() {
        assert_eq!(
            format_workspace_path("./crates/forge-cli/src/lib.rs", Some("S0024-B001-T01")),
            "crates/forge-cli/src/lib.rs"
        );
    }

    #[test]
    fn should_not_strip_path_with_workspaces_as_substring_of_folder_name() {
        // Negative test: my_workspaces is not a segment boundary match
        let path = "/Users/u/my_workspaces/repo/src/lib.rs";
        assert_eq!(
            format_workspace_path(path, Some("S0024-B001-T01")),
            "/Users/u/my_workspaces/repo/src/lib.rs"
        );
        assert_eq!(
            format_workspace_path(path, None),
            "/Users/u/my_workspaces/repo/src/lib.rs"
        );
    }

    #[test]
    fn should_prefer_runtime_workspace_even_when_earlier_workspaces_in_path() {
        // Counter-example test: path contains workspaces/ earlier in directory tree
        let path = "/home/u/workspaces/proj/forge/_runtime/workspaces/S0024-B001-T01/crates/x.rs";
        assert_eq!(
            format_workspace_path(path, Some("S0024-B001-T01")),
            "crates/x.rs"
        );
        assert_eq!(
            format_workspace_path(path, None),
            "crates/x.rs"
        );
    }

    #[test]
    fn should_preserve_workspace_path_belonging_to_another_task_when_global_id_is_provided() {
        // Negative test: path targets a different workspace than the current global_id
        let path = "/Users/u/forge/_runtime/workspaces/S9999-B999-T99/crates/other.rs";
        assert_eq!(
            format_workspace_path(path, Some("S0024-B001-T01")),
            "/Users/u/forge/_runtime/workspaces/S9999-B999-T99/crates/other.rs"
        );
    }

    #[test]
    fn should_handle_empty_path() {
        assert_eq!(format_workspace_path("", Some("S0024-B001-T01")), "");
        assert_eq!(format_workspace_path("", None), "");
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
        assert_eq!(
            ctx.critical_error.as_deref(),
            Some("Quota exceeded: 429")
        );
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
}

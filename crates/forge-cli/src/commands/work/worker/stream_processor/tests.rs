use super::*;

#[test]
fn should_parse_init_event() {
    let line = r#"{"event":"init","conversation_id":"abc-123","init":{}}"#;
    let mut critical_error = None;
    let mut last_line = None;
    let mut text_buffer = String::new();
    let mut ctx = StreamContext {
        agent_tag: "CHIEF",
        global_id: "S0001-B001-T01",
        critical_error: &mut critical_error,
        last_line: &mut last_line,
        text_buffer: &mut text_buffer,
    };

    let handled = process_stream_line(line, &mut None, &mut ctx);
    assert!(handled);
    assert_eq!(
        last_line.as_deref(),
        Some("Session initialized (Conversation: abc-123)")
    );
}

#[test]
fn should_parse_step_update_tool_call() {
    let line = r#"{"event":"step_update","step_update":{"step_index":2,"state":"ACTIVE","step_type":"tool","tool_name":"run_command","tool_info":{"name":"run_command","parameters":{"CommandLine":"cargo test"}}}}"#;
    let mut critical_error = None;
    let mut last_line = None;
    let mut text_buffer = String::new();
    let mut ctx = StreamContext {
        agent_tag: "SMITH",
        global_id: "S0001-B001-T01",
        critical_error: &mut critical_error,
        last_line: &mut last_line,
        text_buffer: &mut text_buffer,
    };

    let handled = process_stream_line(line, &mut None, &mut ctx);
    assert!(handled);
    assert_eq!(last_line.as_deref(), Some("$ cargo test"));
}

#[test]
fn should_parse_furnace_mcp_tool_call_with_furnace_schema() {
    let line = r#"{"event":"step_update","step_update":{"step_index":3,"state":"ACTIVE","step_type":"tool","tool_name":"call_mcp_tool","tool_info":{"name":"call_mcp_tool","parameters":{"ServerName":"furnace","ToolName":"transition_task","Arguments":{"from_status":"REVIEW","to_status":"PROPOSED","to_phase":"PROPOSED"}}}}}"#;
    let mut critical_error = None;
    let mut last_line = None;
    let mut text_buffer = String::new();
    let mut ctx = StreamContext {
        agent_tag: "CHIEF",
        global_id: "S0001-B001-T01",
        critical_error: &mut critical_error,
        last_line: &mut last_line,
        text_buffer: &mut text_buffer,
    };

    let handled = process_stream_line(line, &mut None, &mut ctx);
    assert!(handled);
    assert_eq!(
        last_line.as_deref(),
        Some("⚡ State Transition: REVIEW -> PROPOSED (Phase: PROPOSED)")
    );
}

#[test]
fn should_buffer_text_deltas_until_newline() {
    let mut critical_error = None;
    let mut last_line = None;
    let mut text_buffer = String::new();
    let mut ctx = StreamContext {
        agent_tag: "CHIEF",
        global_id: "S0001-B001-T01",
        critical_error: &mut critical_error,
        last_line: &mut last_line,
        text_buffer: &mut text_buffer,
    };

    // Chunk 1: Incomplete word at end
    let chunk1 = r#"{"event":"step_update","step_update":{"step_index":24,"state":"ACTIVE","step_type":"agent_response","text_delta":"The interactive DOM tests h"}}"#;
    process_stream_line(chunk1, &mut None, &mut ctx);
    // Nothing printed yet because there is no newline
    assert_eq!(ctx.last_line.as_deref(), None);
    assert_eq!(ctx.text_buffer.as_str(), "The interactive DOM tests h");

    // Chunk 2: Completes word and includes newline
    let chunk2 = r#"{"event":"step_update","step_update":{"step_index":24,"state":"ACTIVE","step_type":"agent_response","text_delta":"ave been verified.\nTrailing part"}}"#;
    process_stream_line(chunk2, &mut None, &mut ctx);
    // Complete line printed without split words!
    assert_eq!(
        ctx.last_line.as_deref(),
        Some("The interactive DOM tests have been verified.")
    );
    assert_eq!(ctx.text_buffer.as_str(), "Trailing part");

    // Chunk 3: End of response flushes trailing part
    let chunk3 = r#"{"event":"step_update","step_update":{"step_index":24,"state":"DONE","step_type":"agent_response"}}"#;
    process_stream_line(chunk3, &mut None, &mut ctx);
    assert_eq!(ctx.last_line.as_deref(), Some("Trailing part"));
    assert!(ctx.text_buffer.is_empty());
}

#[test]
fn should_parse_tool_error_detail() {
    let line = r#"{"event":"step_update","step_update":{"step_index":22,"state":"ERROR","step_type":"tool","tool_name":"manage_task","error":{"type":"TOOL_ERROR","message":"cannot kill task \"task-14\": task is not running"}}}"#;
    let mut critical_error = None;
    let mut last_line = None;
    let mut text_buffer = String::new();
    let mut ctx = StreamContext {
        agent_tag: "CHIEF",
        global_id: "S0001-B001-T01",
        critical_error: &mut critical_error,
        last_line: &mut last_line,
        text_buffer: &mut text_buffer,
    };

    let handled = process_stream_line(line, &mut None, &mut ctx);
    assert!(handled);
    assert_eq!(
        ctx.last_line.as_deref(),
        Some("⚠ Tool Failed (manage_task): cannot kill task \"task-14\": task is not running")
    );

    // BDD scenario: manage_task with message task not running
    let line_bdd = r#"{"event":"step_update","step_update":{"step_index":23,"state":"ERROR","step_type":"tool","tool_name":"manage_task","error":{"message":"task not running"}}}"#;
    let handled2 = process_stream_line(line_bdd, &mut None, &mut ctx);
    assert!(handled2);
    assert_eq!(
        ctx.last_line.as_deref(),
        Some("⚠ Tool Failed (manage_task): task not running")
    );

    // Without tool_name
    let line_no_tool = r#"{"event":"step_update","step_update":{"step_index":24,"state":"ERROR","step_type":"tool","error":{"message":"unknown error"}}}"#;
    let handled3 = process_stream_line(line_no_tool, &mut None, &mut ctx);
    assert!(handled3);
    assert_eq!(
        ctx.last_line.as_deref(),
        Some("⚠ Tool Failed: unknown error")
    );
}

#[test]
fn should_parse_result_error() {
    let line = r#"{"event":"result","result":{"status":"ERROR","error":"Quota exceeded: 429","duration_seconds":1.2}}"#;
    let mut critical_error = None;
    let mut last_line = None;
    let mut text_buffer = String::new();
    let mut ctx = StreamContext {
        agent_tag: "SMITH",
        global_id: "S0001-B001-T01",
        critical_error: &mut critical_error,
        last_line: &mut last_line,
        text_buffer: &mut text_buffer,
    };

    let handled = process_stream_line(line, &mut None, &mut ctx);
    assert!(handled);
    assert_eq!(critical_error.as_deref(), Some("Quota exceeded: 429"));
    assert_eq!(
        last_line.as_deref(),
        Some("❌ Engine Error: Quota exceeded: 429")
    );
}

#[test]
fn should_return_false_for_non_json_lines() {
    let line = "Some random unformatted stdout line";
    let mut critical_error = None;
    let mut last_line = None;
    let mut text_buffer = String::new();
    let mut ctx = StreamContext {
        agent_tag: "SMITH",
        global_id: "S0001-B001-T01",
        critical_error: &mut critical_error,
        last_line: &mut last_line,
        text_buffer: &mut text_buffer,
    };

    let handled = process_stream_line(line, &mut None, &mut ctx);
    assert!(!handled);
}

#[test]
fn should_format_eager_mcp_tool_call() {
    let line = r#"{"event":"step_update","step_update":{"step_index":4,"state":"ACTIVE","step_type":"tool","tool_name":"mcp_furnace_transition_task","tool_info":{"name":"mcp_furnace_transition_task","parameters":{"from_status":"REVIEW","to_status":"PROPOSED"}}}}"#;
    let mut critical_error = None;
    let mut last_line = None;
    let mut text_buffer = String::new();
    let mut ctx = StreamContext {
        agent_tag: "CHIEF",
        global_id: "S0001-B001-T01",
        critical_error: &mut critical_error,
        last_line: &mut last_line,
        text_buffer: &mut text_buffer,
    };

    let handled = process_stream_line(line, &mut None, &mut ctx);
    assert!(handled);
    assert_eq!(
        last_line.as_deref(),
        Some("⚡ State Transition: REVIEW -> PROPOSED")
    );
}

#[test]
fn should_strip_workspace_prefix_with_option_c_normalization() {
    assert_eq!(
        format_workspace_path(
            "/Users/l.bertrand/dev/personal/forge/forge/_runtime/workspaces/S0024-B001-T01/crates/forge-cli/src/lib.rs"
        ),
        "crates/forge-cli/src/lib.rs"
    );
    assert_eq!(
        format_workspace_path(
            "/Users/someone/workspaces/S0024-B001-T01/crates/forge-core/src/pure.rs"
        ),
        "crates/forge-core/src/pure.rs"
    );
    assert_eq!(
        format_workspace_path("crates/forge-cli/src/lib.rs"),
        "crates/forge-cli/src/lib.rs"
    );
    assert_eq!(
        format_workspace_path("./crates/forge-cli/src/lib.rs"),
        "crates/forge-cli/src/lib.rs"
    );
}

#[test]
fn should_format_read_file_tool_call_with_line_bounds_and_workspace_relative_path() {
    let line = r#"{"event":"step_update","step_update":{"step_index":5,"state":"ACTIVE","step_type":"tool","tool_name":"read_file","tool_info":{"name":"read_file","parameters":{"Path":"/Users/someone/forge/_runtime/workspaces/S0024-B001-T01/crates/forge-cli/src/lib.rs","StartLine":25,"EndLine":60}}}}"#;
    let mut critical_error = None;
    let mut last_line = None;
    let mut text_buffer = String::new();
    let mut ctx = StreamContext {
        agent_tag: "SMITH",
        global_id: "S0024-B001-T01",
        critical_error: &mut critical_error,
        last_line: &mut last_line,
        text_buffer: &mut text_buffer,
    };

    let handled = process_stream_line(line, &mut None, &mut ctx);
    assert!(handled);
    assert_eq!(
        ctx.last_line.as_deref(),
        Some("🔍 Read: crates/forge-cli/src/lib.rs (L25-60)")
    );

    // Also test without line numbers
    let line_no_bounds = r#"{"event":"step_update","step_update":{"step_index":6,"state":"ACTIVE","step_type":"tool","tool_name":"read_file","tool_info":{"name":"read_file","parameters":{"Path":"crates/forge-cli/src/lib.rs"}}}}"#;
    let handled2 = process_stream_line(line_no_bounds, &mut None, &mut ctx);
    assert!(handled2);
    assert_eq!(
        ctx.last_line.as_deref(),
        Some("🔍 Read: crates/forge-cli/src/lib.rs")
    );
}

#[test]
fn should_format_read_file_and_view_file_step_output() {
    let line = r#"{"event":"step_update","step_update":{"step_index":7,"state":"ACTIVE","step_type":"tool","tool_name":"read_file","tool_info":{"name":"read_file","parameters":{"Path":".system_generated/steps/14/output.txt"}}}}"#;
    let mut critical_error = None;
    let mut last_line = None;
    let mut text_buffer = String::new();
    let mut ctx = StreamContext {
        agent_tag: "SMITH",
        global_id: "S0024-B001-T01",
        critical_error: &mut critical_error,
        last_line: &mut last_line,
        text_buffer: &mut text_buffer,
    };

    let handled = process_stream_line(line, &mut None, &mut ctx);
    assert!(handled);
    assert_eq!(ctx.last_line.as_deref(), Some("🔍 Read Output: step 14"));

    // Absolute path with view_file
    let line_view = r#"{"event":"step_update","step_update":{"step_index":8,"state":"ACTIVE","step_type":"tool","tool_name":"view_file","tool_info":{"name":"view_file","parameters":{"AbsolutePath":"/Users/someone/forge/_runtime/workspaces/S0024-B001-T01/.system_generated/steps/42/output.txt"}}}}"#;
    let handled2 = process_stream_line(line_view, &mut None, &mut ctx);
    assert!(handled2);
    assert_eq!(ctx.last_line.as_deref(), Some("🔍 Read Output: step 42"));
}

#[test]
fn should_format_write_file_and_write_to_file_with_append_and_workspace_path() {
    let line_append = r#"{"event":"step_update","step_update":{"step_index":9,"state":"ACTIVE","step_type":"tool","tool_name":"write_file","tool_info":{"name":"write_file","parameters":{"Path":"/Users/someone/forge/_runtime/workspaces/S0024-B001-T01/crates/forge-cli/src/main.rs","Append":true}}}}"#;
    let mut critical_error = None;
    let mut last_line = None;
    let mut text_buffer = String::new();
    let mut ctx = StreamContext {
        agent_tag: "SMITH",
        global_id: "S0024-B001-T01",
        critical_error: &mut critical_error,
        last_line: &mut last_line,
        text_buffer: &mut text_buffer,
    };

    let handled = process_stream_line(line_append, &mut None, &mut ctx);
    assert!(handled);
    assert_eq!(
        ctx.last_line.as_deref(),
        Some("✎ Append: crates/forge-cli/src/main.rs")
    );

    let line_write = r#"{"event":"step_update","step_update":{"step_index":10,"state":"ACTIVE","step_type":"tool","tool_name":"write_file","tool_info":{"name":"write_file","parameters":{"Path":"crates/forge-cli/src/main.rs","Append":false}}}}"#;
    let handled2 = process_stream_line(line_write, &mut None, &mut ctx);
    assert!(handled2);
    assert_eq!(
        ctx.last_line.as_deref(),
        Some("✎ Write: crates/forge-cli/src/main.rs")
    );

    let line_legacy = r#"{"event":"step_update","step_update":{"step_index":11,"state":"ACTIVE","step_type":"tool","tool_name":"write_to_file","tool_info":{"name":"write_to_file","parameters":{"TargetFile":"/Users/someone/workspaces/S0024-B001-T01/crates/forge-core/src/lib.rs"}}}}"#;
    let handled3 = process_stream_line(line_legacy, &mut None, &mut ctx);
    assert!(handled3);
    assert_eq!(
        ctx.last_line.as_deref(),
        Some("✎ Write: crates/forge-core/src/lib.rs")
    );
}

#[test]
fn should_format_edit_file_and_replace_file_content_with_workspace_path() {
    let line_edit = r#"{"event":"step_update","step_update":{"step_index":12,"state":"ACTIVE","step_type":"tool","tool_name":"edit_file","tool_info":{"name":"edit_file","parameters":{"Path":"/Users/someone/workspaces/S0024-B001-T01/crates/forge-core/src/pure.rs"}}}}"#;
    let mut critical_error = None;
    let mut last_line = None;
    let mut text_buffer = String::new();
    let mut ctx = StreamContext {
        agent_tag: "SMITH",
        global_id: "S0024-B001-T01",
        critical_error: &mut critical_error,
        last_line: &mut last_line,
        text_buffer: &mut text_buffer,
    };

    let handled = process_stream_line(line_edit, &mut None, &mut ctx);
    assert!(handled);
    assert_eq!(
        ctx.last_line.as_deref(),
        Some("✎ Edit: crates/forge-core/src/pure.rs")
    );

    let line_replace = r#"{"event":"step_update","step_update":{"step_index":13,"state":"ACTIVE","step_type":"tool","tool_name":"replace_file_content","tool_info":{"name":"replace_file_content","parameters":{"TargetFile":"/Users/someone/forge/_runtime/workspaces/S0024-B001-T01/crates/forge-cli/src/main.rs"}}}}"#;
    let handled2 = process_stream_line(line_replace, &mut None, &mut ctx);
    assert!(handled2);
    assert_eq!(
        ctx.last_line.as_deref(),
        Some("✎ Edit: crates/forge-cli/src/main.rs")
    );
}

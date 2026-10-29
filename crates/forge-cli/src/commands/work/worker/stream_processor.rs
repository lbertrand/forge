use crate::commands::work::utils::timestamp;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(tag = "event")]
pub enum AgentStreamEvent {
    #[serde(rename = "init")]
    Init {
        #[serde(default)]
        conversation_id: Option<String>,
        #[serde(default)]
        init: Option<serde_json::Value>,
    },
    #[serde(rename = "step_update")]
    StepUpdate { step_update: Box<StepUpdatePayload> },
    #[serde(rename = "result")]
    Result { result: ResultPayload },
}

#[derive(Debug, Deserialize)]
pub struct StepUpdatePayload {
    #[serde(default)]
    pub step_index: Option<usize>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub step_type: Option<String>,
    #[serde(default)]
    pub tool_name: Option<String>,
    #[serde(default)]
    pub tool_info: Option<serde_json::Value>,
    #[serde(default)]
    pub tool_response: Option<serde_json::Value>,
    #[serde(default)]
    pub error: Option<serde_json::Value>,
    #[serde(default)]
    pub text_delta: Option<String>,
    #[serde(default)]
    pub duration_seconds: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct ResultPayload {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub response: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub duration_seconds: Option<f64>,
}

pub struct StreamContext<'a> {
    pub agent_tag: &'a str,
    pub global_id: &'a str,
    pub critical_error: &'a mut Option<String>,
    pub last_line: &'a mut Option<String>,
    pub text_buffer: &'a mut String,
}

pub fn flush_text_buffer(context: &mut StreamContext<'_>) {
    if !context.text_buffer.is_empty() {
        let content = std::mem::take(context.text_buffer);
        for line in content.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() && !is_trivial_response_line(trimmed) {
                print_line(context, trimmed);
            }
        }
    }
}

/// Processes a single line from the agent output stream.
/// Returns `true` if the line was recognized and handled as an NDJSON stream event,
/// or `false` if it should fall back to legacy/plain-text processing.
pub fn process_stream_line(
    line: &str,
    log_file: &mut Option<std::fs::File>,
    context: &mut StreamContext<'_>,
) -> bool {
    // Persistence Gate: Write every raw line to the audit log file
    if let Some(f) = log_file.as_mut() {
        use std::io::Write;
        let _ = writeln!(f, "{line}");
        let _ = f.flush();
    }

    let trimmed = line.trim();
    if trimmed.is_empty() {
        return true;
    }

    if let Ok(event) = serde_json::from_str::<AgentStreamEvent>(trimmed) {
        handle_agent_stream_event(event, context);
        true
    } else {
        false
    }
}

fn handle_agent_stream_event(event: AgentStreamEvent, context: &mut StreamContext<'_>) {
    match event {
        AgentStreamEvent::Init {
            conversation_id, ..
        } => {
            flush_text_buffer(context);
            if let Some(cid) = conversation_id {
                let msg = format!("Session initialized (Conversation: {cid})");
                print_line(context, &msg);
            }
        }
        AgentStreamEvent::StepUpdate { step_update } => {
            handle_step_update(*step_update, context);
        }
        AgentStreamEvent::Result { result } => {
            flush_text_buffer(context);
            if let Some(status) = result.status.as_deref()
                && status == "ERROR"
            {
                let err_msg = result
                    .error
                    .unwrap_or_else(|| "Unknown error in result event".to_string());
                *context.critical_error = Some(err_msg.clone());
                print_line(context, &format!("❌ Engine Error: {err_msg}"));
            }
        }
    }
}

fn handle_step_update(payload: StepUpdatePayload, context: &mut StreamContext<'_>) {
    let state = payload.state.as_deref().unwrap_or("");
    let step_type = payload.step_type.as_deref().unwrap_or("");

    match step_type {
        "tool" => {
            flush_text_buffer(context);
            if state == "ACTIVE" {
                if let Some(tool_name) = payload.tool_name.as_deref() {
                    let tool_params = payload
                        .tool_info
                        .as_ref()
                        .and_then(|info| info.get("parameters"));
                    let summary = format_tool_call(tool_name, tool_params);
                    print_line(context, &summary);
                }
            } else if state == "ERROR" {
                let err_detail = extract_tool_error(&payload);
                if let Some(tool_name) = payload.tool_name.as_deref().filter(|s| !s.is_empty()) {
                    print_line(context, &format!("⚠ Tool Failed ({tool_name}): {err_detail}"));
                } else {
                    print_line(context, &format!("⚠ Tool Failed: {err_detail}"));
                }
            }
        }
        "agent_response" => {
            if let Some(delta) = payload.text_delta {
                context.text_buffer.push_str(&delta);

                if let Some(last_newline_idx) = context.text_buffer.rfind('\n') {
                    let complete_part = context.text_buffer[..last_newline_idx].to_string();
                    let remaining = context.text_buffer[last_newline_idx + 1..].to_string();
                    *context.text_buffer = remaining;

                    for line in complete_part.lines() {
                        let trimmed = line.trim();
                        if !trimmed.is_empty() && !is_trivial_response_line(trimmed) {
                            print_line(context, trimmed);
                        }
                    }
                }
            }

            if state == "COMPLETED" || state == "COMPLETE" || state == "DONE" {
                flush_text_buffer(context);
            }
        }
        _ => {
            if state == "COMPLETED" || state == "COMPLETE" || state == "DONE" {
                flush_text_buffer(context);
            }
        }
    }
}

pub fn extract_tool_error(payload: &StepUpdatePayload) -> String {
    if let Some(err_val) = &payload.error {
        if let Some(msg) = err_val.get("message").and_then(|m| m.as_str()) {
            return truncate_error_detail(msg.trim());
        }
        if let Some(s) = err_val.as_str() {
            return truncate_error_detail(s.trim());
        }
    }
    if let Some(output) = payload
        .tool_info
        .as_ref()
        .and_then(|info| info.get("output"))
        .and_then(|o| o.as_str())
    {
        let trimmed = output.trim();
        if let Some(stripped) = trimmed.strip_prefix("Encountered error in step execution: ") {
            return truncate_error_detail(stripped.trim());
        }
        return truncate_error_detail(trimmed);
    }
    if let Some(resp) = &payload.tool_response {
        if let Some(s) = resp.as_str() {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return truncate_error_detail(trimmed);
            }
        }
        if let Some(err) = resp.get("error").and_then(|e| e.as_str()) {
            return truncate_error_detail(err.trim());
        }
        if let Some(msg) = resp.get("message").and_then(|m| m.as_str()) {
            return truncate_error_detail(msg.trim());
        }
        if let Some(arr) = resp.get("content").and_then(|c| c.as_array()) {
            for item in arr {
                if let Some(text) = item.get("text").and_then(|t| t.as_str()) {
                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        return truncate_error_detail(trimmed);
                    }
                }
            }
        }
    }
    "Tool execution failed".to_string()
}

pub fn format_workspace_path(path: &str) -> String {
    let trimmed = path.trim();
    if let Some(idx) = trimmed.find("workspaces/") {
        let after = &trimmed[idx + "workspaces/".len()..];
        if let Some((_gid, rel)) = after.split_once('/') {
            return rel.trim_start_matches('/').to_string();
        }
    }
    trimmed.strip_prefix("./").unwrap_or(trimmed).to_string()
}

fn extract_path_param<'a>(params: Option<&'a serde_json::Value>) -> &'a str {
    params
        .and_then(|p| {
            p.get("Path")
                .or_else(|| p.get("path"))
                .or_else(|| p.get("file_path"))
                .or_else(|| p.get("FilePath"))
                .or_else(|| p.get("AbsolutePath"))
                .or_else(|| p.get("TargetFile"))
                .or_else(|| p.get("target_file"))
                .or_else(|| p.get("Target"))
                .or_else(|| p.get("target"))
        })
        .and_then(|v| v.as_str())
        .unwrap_or("")
}

fn extract_step_output_number(raw_path: &str) -> Option<String> {
    let p = std::path::Path::new(raw_path);
    if p.file_name()?.to_str()? == "output.txt" {
        let parent = p.parent()?;
        let step_name = parent.file_name()?.to_str()?;
        if let Some(grandparent) = parent.parent() {
            if grandparent.file_name()?.to_str()? == "steps" {
                return Some(step_name.to_string());
            }
        }
        if raw_path.contains("steps/") {
            return Some(step_name.to_string());
        }
    }
    None
}

fn extract_line_bounds(params: Option<&serde_json::Value>) -> Option<String> {
    let p = params?;
    let start = p
        .get("StartLine")
        .or_else(|| p.get("start_line"))
        .or_else(|| p.get("start"))
        .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())));
    let end = p
        .get("EndLine")
        .or_else(|| p.get("end_line"))
        .or_else(|| p.get("end"))
        .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())));

    match (start, end) {
        (Some(s), Some(e)) => Some(format!("(L{s}-{e})")),
        (Some(s), None) => Some(format!("(L{s})")),
        (None, Some(e)) => Some(format!("(L1-{e})")),
        (None, None) => None,
    }
}

fn format_read_file(params: Option<&serde_json::Value>) -> String {
    let raw_path = extract_path_param(params);
    if let Some(step_num) = extract_step_output_number(raw_path) {
        return format!("🔍 Read Output: step {step_num}");
    }
    let norm = format_workspace_path(raw_path);
    if let Some(b) = extract_line_bounds(params) {
        format!("🔍 Read: {norm} {b}")
    } else {
        format!("🔍 Read: {norm}")
    }
}

fn is_append_param(params: Option<&serde_json::Value>) -> bool {
    params
        .and_then(|p| p.get("Append").or_else(|| p.get("append")))
        .map(|v| {
            v.as_bool().unwrap_or(false)
                || v.as_str().map(|s| s.eq_ignore_ascii_case("true")).unwrap_or(false)
        })
        .unwrap_or(false)
}

fn format_write_file(params: Option<&serde_json::Value>) -> String {
    let raw_path = extract_path_param(params);
    let norm = format_workspace_path(raw_path);
    if is_append_param(params) {
        format!("✎ Append: {norm}")
    } else {
        format!("✎ Write: {norm}")
    }
}

fn format_edit_file(params: Option<&serde_json::Value>) -> String {
    let raw_path = extract_path_param(params);
    let norm = format_workspace_path(raw_path);
    format!("✎ Edit: {norm}")
}

fn truncate_error_detail(err: &str) -> String {
    let first_line = err.lines().next().unwrap_or(err).trim();
    if first_line.len() > 120 {
        let prefix: String = first_line.chars().take(120).collect();
        format!("{prefix}...")
    } else {
        first_line.to_string()
    }
}

fn format_transition_task(args: Option<&serde_json::Value>) -> String {
    let from = args
        .and_then(|p| {
            p.get("from_status")
                .or_else(|| p.get("from"))
                .or_else(|| p.get("current_status"))
        })
        .and_then(|s| s.as_str())
        .unwrap_or("?");
    let to = args
        .and_then(|p| {
            p.get("to_status")
                .or_else(|| p.get("to"))
                .or_else(|| p.get("status"))
        })
        .and_then(|s| s.as_str())
        .unwrap_or("?");
    let to_phase = args
        .and_then(|p| p.get("to_phase").or_else(|| p.get("phase")))
        .and_then(|s| s.as_str());

    if let Some(phase) = to_phase {
        format!("⚡ State Transition: {from} -> {to} (Phase: {phase})")
    } else {
        format!("⚡ State Transition: {from} -> {to}")
    }
}

fn format_transition_pulse_phase(args: Option<&serde_json::Value>) -> String {
    let from = args
        .and_then(|p| p.get("from_phase").or_else(|| p.get("from")))
        .and_then(|s| s.as_str());
    let to = args
        .and_then(|p| {
            p.get("to_phase")
                .or_else(|| p.get("phase"))
                .or_else(|| p.get("target_phase"))
        })
        .and_then(|s| s.as_str())
        .unwrap_or("?");

    if let Some(from_p) = from {
        format!("⚡ Phase Transition: {from_p} -> {to}")
    } else {
        format!("⚡ Phase Transition: -> {to}")
    }
}

fn format_append_finding(args: Option<&serde_json::Value>) -> String {
    let verdict = args
        .and_then(|p| p.get("verdict"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let finding_type = args
        .and_then(|p| p.get("type").or_else(|| p.get("entry_type")))
        .and_then(|t| t.as_str())
        .unwrap_or("FINDING");
    if !verdict.is_empty() {
        format!("📋 Verdict Recorded: {verdict}")
    } else {
        format!("📋 {finding_type} Recorded")
    }
}

pub fn format_tool_call(tool_name: &str, params: Option<&serde_json::Value>) -> String {
    if tool_name == "call_mcp_tool" {
        if let Some(p) = params {
            let server = p.get("ServerName").and_then(|s| s.as_str()).unwrap_or("");
            let mcp_tool = p.get("ToolName").and_then(|t| t.as_str()).unwrap_or("");
            let args = p.get("Arguments");

            return format_mcp_tool_call(server, mcp_tool, args);
        }
        return "⚡ Tool: call_mcp_tool".to_string();
    }

    if let Some(stripped) = tool_name.strip_prefix("mcp_")
        && let Some((server, mcp_tool)) = stripped.split_once('_')
    {
        return format_mcp_tool_call(server, mcp_tool, params);
    }

    match tool_name {
        "transition_task" => format_transition_task(params),
        "transition_pulse_phase" => format_transition_pulse_phase(params),
        "append_finding" => format_append_finding(params),
        "run_command" => {
            let cmd = params
                .and_then(|p| p.get("CommandLine"))
                .and_then(|c| c.as_str())
                .unwrap_or("");
            let preview = if cmd.len() > 80 {
                let prefix: String = cmd.chars().take(80).collect();
                format!("{prefix}...")
            } else {
                cmd.to_string()
            };
            format!("$ {preview}")
        }
        "read_file" | "view_file" => format_read_file(params),
        "write_file" | "write_to_file" => format_write_file(params),
        "edit_file" | "replace_file_content" => format_edit_file(params),
        "list_dir" => {
            let target = params
                .and_then(|p| p.get("DirectoryPath"))
                .and_then(|t| t.as_str())
                .unwrap_or("");
            let dir_name = std::path::Path::new(target)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(target);
            format!("🔍 List: {dir_name}")
        }
        "grep_search" => {
            let query = params
                .and_then(|p| p.get("Query"))
                .and_then(|q| q.as_str())
                .unwrap_or("");
            format!("🔍 Grep: {query}")
        }
        "find_by_name" => {
            let pattern = params
                .and_then(|p| p.get("Pattern"))
                .and_then(|p| p.as_str())
                .unwrap_or("");
            format!("🔍 Find: {pattern}")
        }
        "manage_task" => {
            let action = params
                .and_then(|p| p.get("Action").or_else(|| p.get("action")))
                .and_then(|a| a.as_str())
                .unwrap_or("task");
            let task_id = params
                .and_then(|p| p.get("TaskId").or_else(|| p.get("task_id")))
                .and_then(|t| t.as_str())
                .unwrap_or("");
            let short_task_id = task_id.split('/').next_back().unwrap_or(task_id);
            if !short_task_id.is_empty() {
                format!("⚙ Task Manager: {action} ({short_task_id})")
            } else {
                format!("⚙ Task Manager: {action}")
            }
        }
        "schedule" => {
            let prompt = params
                .and_then(|p| p.get("Prompt").or_else(|| p.get("prompt")))
                .and_then(|s| s.as_str())
                .unwrap_or("");
            if prompt.len() > 60 {
                let prefix: String = prompt.chars().take(60).collect();
                format!("⏱ Schedule: {prefix}...")
            } else if !prompt.is_empty() {
                format!("⏱ Schedule: {prompt}")
            } else {
                "⏱ Schedule Timer".to_string()
            }
        }
        "send_message" => {
            let recipient = params
                .and_then(|p| p.get("Recipient").or_else(|| p.get("recipient")))
                .and_then(|r| r.as_str())
                .unwrap_or("agent");
            format!("✉ Message: -> {recipient}")
        }
        "invoke_subagent" => "🤖 Subagent Invoked".to_string(),
        _ => format!("● Tool: {tool_name}"),
    }
}

fn format_mcp_tool_call(server: &str, tool: &str, args: Option<&serde_json::Value>) -> String {
    if server == "furnace" {
        match tool {
            "transition_task" => format_transition_task(args),
            "transition_pulse_phase" => format_transition_pulse_phase(args),
            "append_finding" => format_append_finding(args),
            "append_audit" => "📝 Furnace Audit Logged".to_string(),
            "industrial_merge" => {
                let id = args
                    .and_then(|p| p.get("global_id"))
                    .and_then(|s| s.as_str())
                    .unwrap_or("");
                if !id.is_empty() {
                    format!("🔀 Merge: {id}")
                } else {
                    "🔀 Merge".to_string()
                }
            }
            "read_pulse" => "📊 Read Pulse".to_string(),
            "read_task_definition" => {
                let task_id = args
                    .and_then(|p| p.get("task_id").or_else(|| p.get("global_id")))
                    .and_then(|s| s.as_str())
                    .unwrap_or("");
                if !task_id.is_empty() {
                    format!("📖 Read Task: {task_id}")
                } else {
                    "📖 Read Task".to_string()
                }
            }
            "read_specification" => {
                let spec_id = args
                    .and_then(|p| p.get("specification_id").or_else(|| p.get("global_id")))
                    .and_then(|s| s.as_str())
                    .unwrap_or("");
                if !spec_id.is_empty() {
                    format!("📖 Read Specification: {spec_id}")
                } else {
                    "📖 Read Specification".to_string()
                }
            }
            "read_blueprint" => {
                let bp_id = args
                    .and_then(|p| p.get("blueprint_id").or_else(|| p.get("global_id")))
                    .and_then(|s| s.as_str())
                    .unwrap_or("");
                if !bp_id.is_empty() {
                    format!("📖 Read Blueprint: {bp_id}")
                } else {
                    "📖 Read Blueprint".to_string()
                }
            }
            "read_findings" => "🔍 Read Findings".to_string(),
            "read_audit_log" => "🔍 Read Audit Log".to_string(),
            "read_gates" => "🔍 Read Gates".to_string(),
            "read_manifest" => "🔍 Read Manifest".to_string(),
            "patch_pulse" => "📝 Patch Pulse".to_string(),
            "patch_crisis" => "🚨 Patch Crisis".to_string(),
            "verify_coverage" => {
                let path = args
                    .and_then(|p| p.get("path"))
                    .and_then(|s| s.as_str())
                    .unwrap_or("");
                let file_name = std::path::Path::new(path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(path);
                if !file_name.is_empty() {
                    format!("🛡 Verify Coverage: {file_name}")
                } else {
                    "🛡 Verify Coverage".to_string()
                }
            }
            "verify_modularity" => {
                let path = args
                    .and_then(|p| p.get("path"))
                    .and_then(|s| s.as_str())
                    .unwrap_or("");
                let file_name = std::path::Path::new(path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(path);
                if !file_name.is_empty() {
                    format!("🛡 Verify Modularity: {file_name}")
                } else {
                    "🛡 Verify Modularity".to_string()
                }
            }
            "verify_purity" => "🛡 Verify Purity".to_string(),
            "verify_ears" => "🛡 Verify EARS".to_string(),
            "verify_bdd" => "🛡 Verify BDD".to_string(),
            _ => format!("⚡ Furnace: {tool}"),
        }
    } else {
        format!("⚡ MCP ({server}): {tool}")
    }
}

fn is_trivial_response_line(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed == "-" || trimmed == "*" || trimmed == "```" {
        return true;
    }
    let lower = trimmed.to_lowercase();
    lower == "ok" || lower == "yes" || lower == "understood." || lower == "done."
}

fn print_line(context: &mut StreamContext<'_>, text: &str) {
    if context.last_line.as_deref() == Some(text) {
        return;
    }
    println!(
        "[{}] [{}] [{}] {}",
        timestamp(),
        context.agent_tag,
        context.global_id,
        text
    );
    *context.last_line = Some(text.to_string());
}

#[cfg(test)]
mod tests {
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
}

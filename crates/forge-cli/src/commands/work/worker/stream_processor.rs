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
    StepUpdate { step_update: StepUpdatePayload },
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
            if let Some(cid) = conversation_id {
                let msg = format!("Session initialized (Conversation: {cid})");
                print_line(context, &msg);
            }
        }
        AgentStreamEvent::StepUpdate { step_update } => {
            handle_step_update(step_update, context);
        }
        AgentStreamEvent::Result { result } => {
            if let Some(status) = result.status.as_deref() {
                if status == "ERROR" {
                    let err_msg = result
                        .error
                        .unwrap_or_else(|| "Unknown error in result event".to_string());
                    *context.critical_error = Some(err_msg.clone());
                    print_line(context, &format!("❌ Engine Error: {err_msg}"));
                } else if status == "SUCCESS" {
                    let dur_str = result
                        .duration_seconds
                        .map_or_else(|| "done".to_string(), |s| format!("{}s", s.round() as u64));
                    print_line(
                        context,
                        &format!("pulse COMPLETED (Turn duration: {dur_str})"),
                    );
                }
            }
        }
    }
}

fn handle_step_update(payload: StepUpdatePayload, context: &mut StreamContext<'_>) {
    let state = payload.state.as_deref().unwrap_or("");
    let step_type = payload.step_type.as_deref().unwrap_or("");

    match step_type {
        "tool" => {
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
                let err_detail = payload
                    .tool_response
                    .as_ref()
                    .and_then(|resp| resp.get("content"))
                    .and_then(|c| c.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|item| item.get("text"))
                    .and_then(|t| t.as_str())
                    .unwrap_or("Tool execution failed");
                print_line(context, &format!("⚠ Tool Failed: {err_detail}"));
            }
        }
        "agent_response" => {
            if let Some(delta) = payload.text_delta {
                for line in delta.lines() {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() && !is_trivial_response_line(trimmed) {
                        print_line(context, trimmed);
                    }
                }
            }
        }
        _ => {}
    }
}

fn format_tool_call(tool_name: &str, params: Option<&serde_json::Value>) -> String {
    if tool_name == "call_mcp_tool" {
        if let Some(p) = params {
            let server = p.get("ServerName").and_then(|s| s.as_str()).unwrap_or("");
            let mcp_tool = p.get("ToolName").and_then(|t| t.as_str()).unwrap_or("");
            let args = p.get("Arguments");

            return format_mcp_tool_call(server, mcp_tool, args);
        }
        return "⚡ Tool: call_mcp_tool".to_string();
    }

    match tool_name {
        "transition_task" => {
            let from = params
                .and_then(|p| p.get("from").or_else(|| p.get("current_status")))
                .and_then(|s| s.as_str())
                .unwrap_or("?");
            let to = params
                .and_then(|p| p.get("to").or_else(|| p.get("status")))
                .and_then(|s| s.as_str())
                .unwrap_or("?");
            format!("⚡ State Transition: {from} -> {to}")
        }
        "transition_pulse_phase" => {
            let phase = params
                .and_then(|p| p.get("phase").or_else(|| p.get("target_phase")))
                .and_then(|s| s.as_str())
                .unwrap_or("?");
            format!("⚡ Phase Transition: -> {phase}")
        }
        "append_finding" => {
            let verdict = params
                .and_then(|p| p.get("verdict"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let finding_type = params
                .and_then(|p| p.get("type").or_else(|| p.get("entry_type")))
                .and_then(|t| t.as_str())
                .unwrap_or("FINDING");
            if !verdict.is_empty() {
                format!("📋 Verdict Recorded: {verdict}")
            } else {
                format!("📋 {finding_type} Recorded")
            }
        }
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
        "write_to_file" => {
            let target = params
                .and_then(|p| p.get("TargetFile"))
                .and_then(|t| t.as_str())
                .unwrap_or("");
            let file_name = std::path::Path::new(target)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(target);
            format!("✎ Write: {file_name}")
        }
        "replace_file_content" => {
            let target = params
                .and_then(|p| p.get("TargetFile"))
                .and_then(|t| t.as_str())
                .unwrap_or("");
            let file_name = std::path::Path::new(target)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(target);
            format!("✎ Edit: {file_name}")
        }
        "view_file" => {
            let target = params
                .and_then(|p| p.get("AbsolutePath"))
                .and_then(|t| t.as_str())
                .unwrap_or("");
            let file_name = std::path::Path::new(target)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(target);
            format!("🔍 View: {file_name}")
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
        _ => format!("● Tool: {tool_name}"),
    }
}

fn format_mcp_tool_call(server: &str, tool: &str, args: Option<&serde_json::Value>) -> String {
    if server == "furnace" {
        match tool {
            "transition_task" => {
                let from = args
                    .and_then(|p| p.get("from").or_else(|| p.get("current_status")))
                    .and_then(|s| s.as_str())
                    .unwrap_or("?");
                let to = args
                    .and_then(|p| p.get("to").or_else(|| p.get("status")))
                    .and_then(|s| s.as_str())
                    .unwrap_or("?");
                format!("⚡ State Transition: {from} -> {to}")
            }
            "transition_pulse_phase" => {
                let phase = args
                    .and_then(|p| p.get("phase").or_else(|| p.get("target_phase")))
                    .and_then(|s| s.as_str())
                    .unwrap_or("?");
                format!("⚡ Phase Transition: -> {phase}")
            }
            "append_finding" => {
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
            "append_audit" => "📝 Furnace Audit Logged".to_string(),
            _ => format!("⚡ Furnace: {tool}"),
        }
    } else {
        format!("⚡ MCP ({server}): {tool}")
    }
}

fn is_trivial_response_line(line: &str) -> bool {
    let lower = line.to_lowercase();
    lower == "ok" || lower == "yes" || lower == "understood." || lower == "```"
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
        let mut ctx = StreamContext {
            agent_tag: "CHIEF",
            global_id: "S0001-B001-T01",
            critical_error: &mut critical_error,
            last_line: &mut last_line,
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
        let mut ctx = StreamContext {
            agent_tag: "SMITH",
            global_id: "S0001-B001-T01",
            critical_error: &mut critical_error,
            last_line: &mut last_line,
        };

        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(last_line.as_deref(), Some("$ cargo test"));
    }

    #[test]
    fn should_parse_furnace_mcp_tool_call() {
        let line = r#"{"event":"step_update","step_update":{"step_index":3,"state":"ACTIVE","step_type":"tool","tool_name":"call_mcp_tool","tool_info":{"name":"call_mcp_tool","parameters":{"ServerName":"furnace","ToolName":"transition_task","Arguments":{"from":"REVIEW","to":"PROPOSED"}}}}}"#;
        let mut critical_error = None;
        let mut last_line = None;
        let mut ctx = StreamContext {
            agent_tag: "CHIEF",
            global_id: "S0001-B001-T01",
            critical_error: &mut critical_error,
            last_line: &mut last_line,
        };

        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(handled);
        assert_eq!(
            last_line.as_deref(),
            Some("⚡ State Transition: REVIEW -> PROPOSED")
        );
    }

    #[test]
    fn should_parse_result_error() {
        let line = r#"{"event":"result","result":{"status":"ERROR","error":"Quota exceeded: 429","duration_seconds":1.2}}"#;
        let mut critical_error = None;
        let mut last_line = None;
        let mut ctx = StreamContext {
            agent_tag: "SMITH",
            global_id: "S0001-B001-T01",
            critical_error: &mut critical_error,
            last_line: &mut last_line,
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
        let mut ctx = StreamContext {
            agent_tag: "SMITH",
            global_id: "S0001-B001-T01",
            critical_error: &mut critical_error,
            last_line: &mut last_line,
        };

        let handled = process_stream_line(line, &mut None, &mut ctx);
        assert!(!handled);
    }
}

use crate::commands::work::utils::timestamp;
use serde::Deserialize;

pub mod formatters;
pub use formatters::{
    format_mcp_tool_call, format_terminal_markdown, format_tool_call, format_workspace_path,
};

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
                let formatted = format_terminal_markdown(trimmed, context.global_id);
                print_line(context, &formatted);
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
                    let summary = format_tool_call(tool_name, tool_params, context.global_id);
                    print_line(context, &summary);
                }
            } else if state == "ERROR" {
                let err_detail = extract_tool_error(&payload);
                if let Some(tool_name) = payload.tool_name.as_deref().filter(|s| !s.is_empty()) {
                    print_line(
                        context,
                        &format!("⚠ Tool Failed ({tool_name}): {err_detail}"),
                    );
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
                            let formatted = format_terminal_markdown(trimmed, context.global_id);
                            print_line(context, &formatted);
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
        if let Some(msg) = err_val
            .get("message")
            .or_else(|| err_val.get("error"))
            .and_then(|m| m.as_str())
        {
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

fn truncate_error_detail(err: &str) -> String {
    let first_line = err.lines().next().unwrap_or(err).trim();
    if first_line.len() > 120 {
        let prefix: String = first_line.chars().take(120).collect();
        format!("{prefix}...")
    } else {
        first_line.to_string()
    }
}

fn is_trivial_response_line(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty()
        || trimmed == "-"
        || trimmed == "*"
        || trimmed == "+"
        || trimmed == "•"
        || trimmed.starts_with("```")
        || trimmed.starts_with("~~~")
    {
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
mod tests;

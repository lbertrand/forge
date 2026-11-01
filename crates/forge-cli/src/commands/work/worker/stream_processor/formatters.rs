pub fn format_workspace_path(path: &str, global_id: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let find_segment = |haystack: &str, needle: &str| -> Option<usize> {
        let mut start = 0;
        while let Some(idx) = haystack[start..].find(needle) {
            let absolute_idx = start + idx;
            if absolute_idx == 0 || haystack.as_bytes()[absolute_idx - 1] == b'/' {
                return Some(absolute_idx);
            }
            start = absolute_idx + 1;
        }
        None
    };

    if !global_id.is_empty() {
        let runtime_pat = format!("_runtime/workspaces/{global_id}/");
        if let Some(idx) = find_segment(trimmed, &runtime_pat) {
            let rel = &trimmed[idx + runtime_pat.len()..];
            return rel.trim_start_matches('/').to_string();
        }

        let ws_pat = format!("workspaces/{global_id}/");
        if let Some(idx) = find_segment(trimmed, &ws_pat) {
            let rel = &trimmed[idx + ws_pat.len()..];
            return rel.trim_start_matches('/').to_string();
        }
    }

    trimmed.strip_prefix("./").unwrap_or(trimmed).to_string()
}

fn extract_path_param(params: Option<&serde_json::Value>) -> &str {
    params
        .and_then(|param_obj| {
            param_obj
                .get("Path")
                .or_else(|| param_obj.get("AbsolutePath"))
                .or_else(|| param_obj.get("TargetFile"))
        })
        .and_then(|value| value.as_str())
        .unwrap_or("")
}

fn extract_step_output_number(raw_path: &str) -> Option<String> {
    let path = std::path::Path::new(raw_path);
    if path.file_name()?.to_str()? == "output.txt" {
        let parent = path.parent()?;
        let step_name = parent.file_name()?.to_str()?;
        let grandparent = parent.parent()?;
        if grandparent.file_name()?.to_str()? != "steps" {
            return None;
        }
        let great_grandparent = grandparent.parent()?;
        if great_grandparent.file_name()?.to_str()? == ".system_generated" {
            return Some(step_name.to_string());
        }
    }
    None
}

fn extract_line_bounds(params: Option<&serde_json::Value>) -> Option<String> {
    let param_obj = params?;
    let start_line = param_obj.get("StartLine").and_then(|value| {
        value
            .as_u64()
            .or_else(|| value.as_str().and_then(|line_str| line_str.parse().ok()))
    });
    let end_line = param_obj.get("EndLine").and_then(|value| {
        value
            .as_u64()
            .or_else(|| value.as_str().and_then(|line_str| line_str.parse().ok()))
    });

    match (start_line, end_line) {
        (Some(start), Some(end)) => Some(format!("(L{start}-{end})")),
        (Some(start), None) => Some(format!("(L{start})")),
        (None, Some(end)) => Some(format!("(L1-{end})")),
        (None, None) => None,
    }
}

fn format_read_file(params: Option<&serde_json::Value>, global_id: &str) -> String {
    let raw_path = extract_path_param(params);
    if let Some(step_number) = extract_step_output_number(raw_path) {
        return format!("🔍 Read Output: step {step_number}");
    }
    let normalized_path = format_workspace_path(raw_path, global_id);
    if let Some(bounds) = extract_line_bounds(params) {
        format!("🔍 Read: {normalized_path} {bounds}")
    } else {
        format!("🔍 Read: {normalized_path}")
    }
}

fn is_append_param(params: Option<&serde_json::Value>) -> bool {
    params
        .and_then(|param_obj| param_obj.get("Append"))
        .is_some_and(|value| {
            value.as_bool().unwrap_or(false)
                || value
                    .as_str()
                    .is_some_and(|string_val| string_val.eq_ignore_ascii_case("true"))
        })
}

fn format_write_file(params: Option<&serde_json::Value>, global_id: &str) -> String {
    let raw_path = extract_path_param(params);
    let normalized_path = format_workspace_path(raw_path, global_id);
    if is_append_param(params) {
        format!("✎ Append: {normalized_path}")
    } else {
        format!("✎ Write: {normalized_path}")
    }
}

fn format_edit_file(params: Option<&serde_json::Value>, global_id: &str) -> String {
    let raw_path = extract_path_param(params);
    let normalized_path = format_workspace_path(raw_path, global_id);
    format!("✎ Edit: {normalized_path}")
}

fn format_transition_task(args: Option<&serde_json::Value>) -> String {
    let from_status = args
        .and_then(|params| {
            params
                .get("from_status")
                .or_else(|| params.get("from"))
                .or_else(|| params.get("current_status"))
        })
        .and_then(|val| val.as_str())
        .unwrap_or("?");
    let to_status = args
        .and_then(|params| {
            params
                .get("to_status")
                .or_else(|| params.get("to"))
                .or_else(|| params.get("status"))
        })
        .and_then(|val| val.as_str())
        .unwrap_or("?");
    let to_phase = args
        .and_then(|params| params.get("to_phase").or_else(|| params.get("phase")))
        .and_then(|val| val.as_str());

    if let Some(phase) = to_phase {
        format!("⚡ State Transition: {from_status} -> {to_status} (Phase: {phase})")
    } else {
        format!("⚡ State Transition: {from_status} -> {to_status}")
    }
}

fn format_transition_pulse_phase(args: Option<&serde_json::Value>) -> String {
    let from_phase = args
        .and_then(|params| params.get("from_phase").or_else(|| params.get("from")))
        .and_then(|val| val.as_str());
    let to_phase = args
        .and_then(|params| {
            params
                .get("to_phase")
                .or_else(|| params.get("phase"))
                .or_else(|| params.get("target_phase"))
        })
        .and_then(|val| val.as_str())
        .unwrap_or("?");

    if let Some(source_phase) = from_phase {
        format!("⚡ Phase Transition: {source_phase} -> {to_phase}")
    } else {
        format!("⚡ Phase Transition: -> {to_phase}")
    }
}

fn format_append_finding(args: Option<&serde_json::Value>) -> String {
    let verdict = args
        .and_then(|params| params.get("verdict"))
        .and_then(|val| val.as_str())
        .unwrap_or("");
    let finding_type = args
        .and_then(|params| params.get("type").or_else(|| params.get("entry_type")))
        .and_then(|val| val.as_str())
        .unwrap_or("FINDING");
    if !verdict.is_empty() {
        format!("📋 Verdict Recorded: {verdict}")
    } else {
        format!("📋 {finding_type} Recorded")
    }
}

fn format_grep_search(params: Option<&serde_json::Value>, global_id: &str) -> String {
    let query_value = params
        .and_then(|param_obj| param_obj.get("Query").or_else(|| param_obj.get("query")))
        .and_then(|val| val.as_str())
        .unwrap_or("");
    let search_path = params
        .and_then(|param_obj| {
            param_obj
                .get("SearchPath")
                .or_else(|| param_obj.get("Path"))
                .or_else(|| param_obj.get("path"))
                .or_else(|| param_obj.get("directory"))
        })
        .and_then(|val| val.as_str())
        .unwrap_or("");
    let normalized_path = format_workspace_path(search_path, global_id);
    if !normalized_path.is_empty() {
        format!("🔍 Grep: \"{query_value}\" in {normalized_path}")
    } else {
        format!("🔍 Grep: {query_value}")
    }
}

fn format_find_by_name(params: Option<&serde_json::Value>, global_id: &str) -> String {
    let pattern_value = params
        .and_then(|param_obj| {
            param_obj
                .get("Pattern")
                .or_else(|| param_obj.get("pattern"))
        })
        .and_then(|val| val.as_str())
        .unwrap_or("");
    let search_path = params
        .and_then(|param_obj| {
            param_obj
                .get("SearchPath")
                .or_else(|| param_obj.get("Path"))
                .or_else(|| param_obj.get("path"))
                .or_else(|| param_obj.get("directory"))
                .or_else(|| param_obj.get("DirectoryPath"))
        })
        .and_then(|val| val.as_str())
        .unwrap_or("");
    let normalized_path = format_workspace_path(search_path, global_id);
    if !normalized_path.is_empty() {
        format!("🔍 Find: \"{pattern_value}\" in {normalized_path}")
    } else {
        format!("🔍 Find: {pattern_value}")
    }
}

pub fn format_tool_call(
    tool_name: &str,
    params: Option<&serde_json::Value>,
    global_id: &str,
) -> String {
    if tool_name == "call_mcp_tool" {
        if let Some(call_params) = params {
            let server_name = call_params
                .get("ServerName")
                .and_then(|val| val.as_str())
                .unwrap_or("");
            let mcp_tool = call_params
                .get("ToolName")
                .and_then(|val| val.as_str())
                .unwrap_or("");
            let args = call_params.get("Arguments");

            return format_mcp_tool_call(server_name, mcp_tool, args);
        }
        return "⚡ Tool: call_mcp_tool".to_string();
    }

    if let Some(stripped) = tool_name.strip_prefix("mcp_")
        && let Some((server_name, mcp_tool)) = stripped.split_once('_')
    {
        return format_mcp_tool_call(server_name, mcp_tool, params);
    }

    match tool_name {
        "transition_task" => format_transition_task(params),
        "transition_pulse_phase" => format_transition_pulse_phase(params),
        "append_finding" => format_append_finding(params),
        "run_command" => {
            let cmd = params
                .and_then(|param_obj| param_obj.get("CommandLine"))
                .and_then(|val| val.as_str())
                .unwrap_or("");
            let preview = if cmd.len() > 80 {
                let prefix: String = cmd.chars().take(80).collect();
                format!("{prefix}...")
            } else {
                cmd.to_string()
            };
            format!("$ {preview}")
        }
        "read_file" | "view_file" => format_read_file(params, global_id),
        "write_file" | "write_to_file" => format_write_file(params, global_id),
        "edit_file" | "replace_file_content" => format_edit_file(params, global_id),
        "list_dir" => {
            let target = params
                .and_then(|param_obj| param_obj.get("DirectoryPath"))
                .and_then(|val| val.as_str())
                .unwrap_or("");
            let dir_name = std::path::Path::new(target)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or(target);
            format!("🔍 List: {dir_name}")
        }
        "grep_search" => format_grep_search(params, global_id),
        "find_by_name" => format_find_by_name(params, global_id),
        "manage_task" => {
            let action = params
                .and_then(|param_obj| param_obj.get("Action").or_else(|| param_obj.get("action")))
                .and_then(|val| val.as_str())
                .unwrap_or("task");
            let task_id = params
                .and_then(|param_obj| param_obj.get("TaskId").or_else(|| param_obj.get("task_id")))
                .and_then(|val| val.as_str())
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
                .and_then(|param_obj| param_obj.get("Prompt").or_else(|| param_obj.get("prompt")))
                .and_then(|val| val.as_str())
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
                .and_then(|param_obj| {
                    param_obj
                        .get("Recipient")
                        .or_else(|| param_obj.get("recipient"))
                })
                .and_then(|val| val.as_str())
                .unwrap_or("agent");
            format!("✉ Message: -> {recipient}")
        }
        "invoke_subagent" => "🤖 Subagent Invoked".to_string(),
        _ => format!("● Tool: {tool_name}"),
    }
}

fn extract_composed_id(args: Option<&serde_json::Value>) -> Option<String> {
    let params = args?;
    if let Some(global_id) = params.get("global_id").and_then(|val| val.as_str())
        && !global_id.is_empty()
    {
        return Some(global_id.to_string());
    }
    let parts: Vec<&str> = ["specification_id", "blueprint_id", "task_id"]
        .into_iter()
        .filter_map(|key| params.get(key).and_then(|val| val.as_str()))
        .filter(|id_str| !id_str.is_empty())
        .collect();

    if parts.is_empty() {
        None
    } else {
        Some(parts.join("-"))
    }
}

fn format_composed_id_tool(label: &str, args: Option<&serde_json::Value>) -> String {
    if let Some(composed_id) = extract_composed_id(args) {
        format!("{label}: {composed_id}")
    } else {
        label.to_string()
    }
}

fn format_verify_path_tool(label: &str, args: Option<&serde_json::Value>) -> String {
    let path_str = args
        .and_then(|params| params.get("path"))
        .and_then(|val| val.as_str())
        .unwrap_or("");
    let file_name_str = std::path::Path::new(path_str)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(path_str);
    if !file_name_str.is_empty() {
        format!("{label}: {file_name_str}")
    } else {
        label.to_string()
    }
}

fn format_verify_id_or_path_tool(label: &str, args: Option<&serde_json::Value>) -> String {
    if let Some(composed_id) = extract_composed_id(args) {
        return format!("{label}: {composed_id}");
    }
    format_verify_path_tool(label, args)
}

fn format_industrial_merge(args: Option<&serde_json::Value>) -> String {
    let global_id = args
        .and_then(|params| params.get("global_id"))
        .and_then(|val| val.as_str())
        .unwrap_or("");
    if !global_id.is_empty() {
        format!("🔀 Merge: {global_id}")
    } else {
        "🔀 Merge".to_string()
    }
}

fn format_furnace_static_tool(tool: &str) -> Option<&'static str> {
    match tool {
        "append_audit" => Some("📝 Furnace Audit Logged"),
        "read_pulse" => Some("📊 Read Pulse"),
        "read_findings" => Some("🔍 Read Findings"),
        "read_audit_log" => Some("🔍 Read Audit Log"),
        "read_gates" => Some("🔍 Read Gates"),
        "read_manifest" => Some("🔍 Read Manifest"),
        "patch_pulse" => Some("📝 Patch Pulse"),
        "patch_crisis" => Some("🚨 Patch Crisis"),
        "verify_purity" => Some("🛡 Verify Purity"),
        "verify_mutation" => Some("🛡 Verify Mutation"),
        "run_quality_gates" => Some("🛡 Run Quality Gates"),
        _ => None,
    }
}

fn format_furnace_tool(tool: &str, args: Option<&serde_json::Value>) -> String {
    if let Some(static_label) = format_furnace_static_tool(tool) {
        return static_label.to_string();
    }

    match tool {
        "transition_task" => format_transition_task(args),
        "transition_pulse_phase" => format_transition_pulse_phase(args),
        "append_finding" => format_append_finding(args),
        "industrial_merge" => format_industrial_merge(args),
        "read_task_definition" => format_composed_id_tool("📖 Read Task", args),
        "write_task_definition" => format_composed_id_tool("📖 Write Task", args),
        "read_specification" => format_composed_id_tool("📖 Read Specification", args),
        "write_specification" => format_composed_id_tool("📖 Write Specification", args),
        "read_blueprint" => format_composed_id_tool("📖 Read Blueprint", args),
        "write_blueprint" => format_composed_id_tool("📖 Write Blueprint", args),
        "verify_coverage" => format_verify_path_tool("🛡 Verify Coverage", args),
        "verify_modularity" => format_verify_path_tool("🛡 Verify Modularity", args),
        "verify_ears" => format_verify_id_or_path_tool("🛡 Verify EARS", args),
        "verify_bdd" => format_verify_id_or_path_tool("🛡 Verify BDD", args),
        _ => format!("⚡ Furnace: {tool}"),
    }
}

pub fn format_mcp_tool_call(server: &str, tool: &str, args: Option<&serde_json::Value>) -> String {
    if server == "furnace" {
        format_furnace_tool(tool, args)
    } else {
        format!("⚡ MCP ({server}): {tool}")
    }
}

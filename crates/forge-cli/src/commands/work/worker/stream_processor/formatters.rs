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
    if let Some(composed_id) = extract_composed_id(args) {
        format!("🔀 Merge: {composed_id}")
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

fn find_matching_close(bytes: &[u8], start: usize, open: u8, close: u8) -> Option<usize> {
    let mut depth = 1;
    let mut idx = start;
    while idx < bytes.len() {
        if bytes[idx] == open {
            depth += 1;
        } else if bytes[idx] == close {
            depth -= 1;
            if depth == 0 {
                return Some(idx);
            }
        }
        idx += 1;
    }
    None
}

fn format_link(label: &str, url: &str, global_id: &str) -> String {
    let raw_label = label.trim().trim_matches('`');
    let clean_label: std::borrow::Cow<'_, str> = if raw_label.starts_with("file://") {
        let p = raw_label.strip_prefix("file://").unwrap_or(raw_label);
        let n = format_workspace_path(p, global_id);
        let file_name = std::path::Path::new(&n)
            .file_name()
            .and_then(|f| f.to_str())
            .unwrap_or(&n)
            .to_string();
        std::borrow::Cow::Owned(file_name)
    } else {
        std::borrow::Cow::Borrowed(raw_label)
    };

    let (file_url, fragment) = match url.split_once('#') {
        Some((u, f)) => (u, f),
        None => (url, ""),
    };

    let line_spec = fragment.replace(['L', 'l'], "");

    if file_url.starts_with("file://") {
        let path_str = file_url.strip_prefix("file://").unwrap_or(file_url);
        let normalized = format_workspace_path(path_str, global_id);
        let file_name = std::path::Path::new(&normalized)
            .file_name()
            .and_then(|f| f.to_str())
            .unwrap_or(&normalized);

        if clean_label == file_name || clean_label == normalized {
            if !line_spec.is_empty() {
                format!("{clean_label}:{line_spec}")
            } else {
                clean_label.to_string()
            }
        } else if clean_label.is_empty() {
            if !line_spec.is_empty() {
                format!("{file_name}:{line_spec}")
            } else {
                file_name.to_string()
            }
        } else if !line_spec.is_empty() {
            format!("{clean_label} ({file_name}:{line_spec})")
        } else {
            format!("{clean_label} ({file_name})")
        }
    } else if file_url.starts_with("http://") || file_url.starts_with("https://") {
        if clean_label.is_empty() || clean_label == url {
            url.to_string()
        } else {
            format!("{clean_label} ({url})")
        }
    } else if file_url.contains('/')
        || file_url.ends_with(".rs")
        || file_url.ends_with(".ts")
        || file_url.ends_with(".js")
        || file_url.ends_with(".md")
    {
        let normalized = format_workspace_path(file_url, global_id);
        let file_name = std::path::Path::new(&normalized)
            .file_name()
            .and_then(|f| f.to_str())
            .unwrap_or(&normalized);

        if clean_label == file_name || clean_label == normalized {
            if !line_spec.is_empty() {
                format!("{clean_label}:{line_spec}")
            } else {
                clean_label.to_string()
            }
        } else if !line_spec.is_empty() {
            format!("{clean_label} ({file_name}:{line_spec})")
        } else {
            format!("{clean_label} ({file_name})")
        }
    } else if !clean_label.is_empty() {
        clean_label.to_string()
    } else {
        url.to_string()
    }
}

fn replace_markdown_links(input: &str, global_id: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut last_copied = 0;

    while i < len {
        if bytes[i] == b'['
            && let Some(close_bracket) = find_matching_close(bytes, i + 1, b'[', b']')
            && close_bracket + 1 < len
            && bytes[close_bracket + 1] == b'('
            && let Some(close_paren) = find_matching_close(bytes, close_bracket + 2, b'(', b')')
        {
            let label = &input[i + 1..close_bracket];
            let url = &input[close_bracket + 2..close_paren];

            result.push_str(&input[last_copied..i]);
            result.push_str(&format_link(label, url, global_id));

            i = close_paren + 1;
            last_copied = i;
            continue;
        }
        i += 1;
    }
    result.push_str(&input[last_copied..]);
    result
}

fn replace_bold(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut i = 0;
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut last_copied = 0;

    while i + 1 < len {
        if bytes[i] == b'*' && bytes[i + 1] == b'*' {
            let start = i + 2;
            let mut close = start;
            let mut found = false;
            while close + 1 < len {
                if bytes[close] == b'*' && bytes[close + 1] == b'*' {
                    found = true;
                    break;
                }
                close += 1;
            }
            if found && close > start {
                let bold_text = &input[start..close];
                result.push_str(&input[last_copied..i]);
                result.push_str(&format!("{}", console::style(bold_text).bold()));
                i = close + 2;
                last_copied = i;
                continue;
            }
        }
        i += 1;
    }
    result.push_str(&input[last_copied..]);
    result
}

fn is_horizontal_rule(s: &str) -> bool {
    let trimmed = s.trim();
    if trimmed.len() < 3 {
        return false;
    }
    let first = trimmed.chars().next().unwrap();
    (first == '-' || first == '*' || first == '_') && trimmed.chars().all(|c| c == first)
}

fn is_table_delimiter(s: &str) -> bool {
    let trimmed = s.trim();
    if trimmed.len() < 2 || !trimmed.starts_with('|') || !trimmed.ends_with('|') {
        return false;
    }
    let mut has_dash = false;
    for c in trimmed.chars() {
        if c == '-' {
            has_dash = true;
        } else if c != '|' && c != ':' && c != ' ' {
            return false;
        }
    }
    has_dash
}

fn format_table_delimiter(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let n = chars.len();
    let mut result = String::with_capacity(line.len() * 3);
    for (i, &c) in chars.iter().enumerate() {
        if c == '|' {
            if i == 0 {
                result.push('├');
            } else if i == n - 1 {
                result.push('┤');
            } else {
                result.push('┼');
            }
        } else if c == '-' || c == ':' {
            result.push('─');
        } else {
            result.push(c);
        }
    }
    format!("{}", console::style(result).dim())
}

fn is_table_row(s: &str) -> bool {
    let trimmed = s.trim();
    trimmed.len() >= 3
        && trimmed.starts_with('|')
        && trimmed.ends_with('|')
        && trimmed[1..trimmed.len() - 1].contains('|')
}

fn format_table_row(line: &str, global_id: &str) -> String {
    let without_links = replace_markdown_links(line, global_id);
    let formatted = replace_bold(&without_links);
    let pipe_styled = format!("{}", console::style("│").dim());
    let mut result = String::with_capacity(formatted.len() + 16);
    let mut chars = formatted.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek() == Some(&'|') {
            result.push('|');
            chars.next();
        } else if c == '|' {
            result.push_str(&pipe_styled);
        } else {
            result.push(c);
        }
    }
    result
}

fn format_alert_callout(tag: &str) -> Option<String> {
    match tag.to_ascii_uppercase().as_str() {
        "NOTE" => Some(format!("{}", console::style("ℹ Note").cyan().bold())),
        "TIP" => Some(format!("{}", console::style("💡 Tip").green().bold())),
        "IMPORTANT" => Some(format!(
            "{}",
            console::style("❗ Important").magenta().bold()
        )),
        "WARNING" => Some(format!("{}", console::style("⚠️  Warning").yellow().bold())),
        "CAUTION" => Some(format!("{}", console::style("🛑 Caution").red().bold())),
        _ => None,
    }
}

/// Formats raw agent markdown lines for clean terminal consumption.
/// Strips redundant file:// URIs, simplifies links, converts bullet lists,
/// and adds terminal styling for headings and bold text.
pub fn format_terminal_markdown(line: &str, global_id: &str) -> String {
    let trimmed_end = line.trim_end();
    if trimmed_end.is_empty() {
        return String::new();
    }

    let indent_len = trimmed_end.len() - trimmed_end.trim_start().len();
    let indent = &trimmed_end[..indent_len];
    let content = &trimmed_end[indent_len..];

    // 1. Code fence lines (```, ```rust, ~~~, ~~~html, etc.) -> suppress
    if content.starts_with("```") || content.starts_with("~~~") {
        return String::new();
    }

    // 2. Horizontal divider lines (---, ----, ***, ___, ----------------...)
    if is_horizontal_rule(content) {
        return format!("{indent}────────────────────────────────────────");
    }

    // 3. Table delimiter line (|---|---|---|)
    if is_table_delimiter(content) {
        return format!("{indent}{}", format_table_delimiter(content));
    }

    // 4. Table data/header row (| col1 | col2 |)
    if is_table_row(content) {
        return format!("{indent}{}", format_table_row(content, global_id));
    }

    // 5. Blockquote check (> or > quote)
    let (quote_prefix, content) = if let Some(stripped) = content.strip_prefix("> ") {
        ("│ ", stripped)
    } else if content == ">" {
        return format!("{indent}│");
    } else {
        ("", content)
    };

    // Alert check inside blockquote: [!NOTE], [!WARNING], [!IMPORTANT], etc.
    if !quote_prefix.is_empty()
        && content.starts_with("[!")
        && let Some(end_bracket) = content.find(']')
    {
        let tag = &content[2..end_bracket];
        if let Some(alert) = format_alert_callout(tag) {
            let remainder = content[end_bracket + 1..].trim();
            if remainder.is_empty() {
                return format!("{indent}{quote_prefix}{alert}");
            } else {
                let formatted_rem = replace_bold(&replace_markdown_links(remainder, global_id));
                return format!("{indent}{quote_prefix}{alert} {formatted_rem}");
            }
        }
    }

    // 6. Heading check (# Heading, ## Heading, etc.)
    if content.starts_with('#') {
        let stripped = content.trim_start_matches('#');
        if stripped.starts_with(' ') || stripped.is_empty() {
            let header_text = stripped.trim();
            if !header_text.is_empty() {
                return format!(
                    "{indent}{quote_prefix}── {} ──",
                    console::style(header_text).bold()
                );
            }
        }
    }

    // 7. Bullet list check (- item, * item, + item, - [x] item, etc.)
    let (bullet, rest) = if let Some(stripped) = content
        .strip_prefix("- [x] ")
        .or_else(|| content.strip_prefix("- [X] "))
        .or_else(|| content.strip_prefix("* [x] "))
        .or_else(|| content.strip_prefix("* [X] "))
    {
        ("✓ ", stripped)
    } else if let Some(stripped) = content
        .strip_prefix("- [ ] ")
        .or_else(|| content.strip_prefix("* [ ] "))
    {
        ("◻ ", stripped)
    } else if let Some(stripped) = content
        .strip_prefix("- ")
        .or_else(|| content.strip_prefix("* "))
        .or_else(|| content.strip_prefix("+ "))
    {
        if indent.is_empty() && quote_prefix.is_empty() {
            ("• ", stripped)
        } else {
            ("- ", stripped)
        }
    } else {
        ("", content)
    };

    // 8. Replace markdown links
    let without_links = replace_markdown_links(rest, global_id);

    // 9. Replace bold formatting
    let formatted = replace_bold(&without_links);

    format!("{indent}{quote_prefix}{bullet}{formatted}")
}

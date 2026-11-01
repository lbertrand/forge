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
        .and_then(|p| {
            p.get("Path")
                .or_else(|| p.get("AbsolutePath"))
                .or_else(|| p.get("TargetFile"))
        })
        .and_then(|v| v.as_str())
        .unwrap_or("")
}

fn extract_step_output_number(raw_path: &str) -> Option<String> {
    let p = std::path::Path::new(raw_path);
    if p.file_name()?.to_str()? == "output.txt" {
        let parent = p.parent()?;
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
    let p = params?;
    let start = p.get("StartLine").and_then(|v| {
        v.as_u64()
            .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
    });
    let end = p.get("EndLine").and_then(|v| {
        v.as_u64()
            .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
    });

    match (start, end) {
        (Some(s), Some(e)) => Some(format!("(L{s}-{e})")),
        (Some(s), None) => Some(format!("(L{s})")),
        (None, Some(e)) => Some(format!("(L1-{e})")),
        (None, None) => None,
    }
}

fn format_read_file(params: Option<&serde_json::Value>, global_id: &str) -> String {
    let raw_path = extract_path_param(params);
    if let Some(step_num) = extract_step_output_number(raw_path) {
        return format!("🔍 Read Output: step {step_num}");
    }
    let norm = format_workspace_path(raw_path, global_id);
    if let Some(b) = extract_line_bounds(params) {
        format!("🔍 Read: {norm} {b}")
    } else {
        format!("🔍 Read: {norm}")
    }
}

fn is_append_param(params: Option<&serde_json::Value>) -> bool {
    params.and_then(|p| p.get("Append")).is_some_and(|v| {
        v.as_bool().unwrap_or(false) || v.as_str().is_some_and(|s| s.eq_ignore_ascii_case("true"))
    })
}

fn format_write_file(params: Option<&serde_json::Value>, global_id: &str) -> String {
    let raw_path = extract_path_param(params);
    let norm = format_workspace_path(raw_path, global_id);
    if is_append_param(params) {
        format!("✎ Append: {norm}")
    } else {
        format!("✎ Write: {norm}")
    }
}

fn format_edit_file(params: Option<&serde_json::Value>, global_id: &str) -> String {
    let raw_path = extract_path_param(params);
    let norm = format_workspace_path(raw_path, global_id);
    format!("✎ Edit: {norm}")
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

pub fn format_tool_call(
    tool_name: &str,
    params: Option<&serde_json::Value>,
    global_id: &str,
) -> String {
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
        "read_file" | "view_file" => format_read_file(params, global_id),
        "write_file" | "write_to_file" => format_write_file(params, global_id),
        "edit_file" | "replace_file_content" => format_edit_file(params, global_id),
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
                .and_then(|p| p.get("Query").or_else(|| p.get("query")))
                .and_then(|q| q.as_str())
                .unwrap_or("");
            let search_path = params
                .and_then(|p| {
                    p.get("SearchPath")
                        .or_else(|| p.get("Path"))
                        .or_else(|| p.get("path"))
                        .or_else(|| p.get("directory"))
                })
                .and_then(|p| p.as_str())
                .unwrap_or("");
            let norm_path = format_workspace_path(search_path, global_id);
            if !norm_path.is_empty() {
                format!("🔍 Grep: \"{query}\" in {norm_path}")
            } else {
                format!("🔍 Grep: {query}")
            }
        }
        "find_by_name" => {
            let pattern = params
                .and_then(|p| p.get("Pattern").or_else(|| p.get("pattern")))
                .and_then(|p| p.as_str())
                .unwrap_or("");
            let search_path = params
                .and_then(|p| {
                    p.get("SearchPath")
                        .or_else(|| p.get("Path"))
                        .or_else(|| p.get("path"))
                        .or_else(|| p.get("directory"))
                        .or_else(|| p.get("DirectoryPath"))
                })
                .and_then(|p| p.as_str())
                .unwrap_or("");
            let norm_path = format_workspace_path(search_path, global_id);
            if !norm_path.is_empty() {
                format!("🔍 Find: \"{pattern}\" in {norm_path}")
            } else {
                format!("🔍 Find: {pattern}")
            }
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

fn extract_composed_id(args: Option<&serde_json::Value>) -> Option<String> {
    let p = args?;
    if let Some(gid) = p.get("global_id").and_then(|v| v.as_str())
        && !gid.is_empty()
    {
        return Some(gid.to_string());
    }
    let spec = p
        .get("specification_id")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let bp = p.get("blueprint_id").and_then(|v| v.as_str()).unwrap_or("");
    let task = p.get("task_id").and_then(|v| v.as_str()).unwrap_or("");

    match (!spec.is_empty(), !bp.is_empty(), !task.is_empty()) {
        (true, true, true) => Some(format!("{spec}-{bp}-{task}")),
        (true, true, false) => Some(format!("{spec}-{bp}")),
        (true, false, true) => Some(format!("{spec}-{task}")),
        (true, false, false) => Some(spec.to_string()),
        (false, true, true) => Some(format!("{bp}-{task}")),
        (false, true, false) => Some(bp.to_string()),
        (false, false, true) => Some(task.to_string()),
        (false, false, false) => None,
    }
}

pub fn format_mcp_tool_call(server: &str, tool: &str, args: Option<&serde_json::Value>) -> String {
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
                if let Some(id) = extract_composed_id(args) {
                    format!("📖 Read Task: {id}")
                } else {
                    "📖 Read Task".to_string()
                }
            }
            "write_task_definition" => {
                if let Some(id) = extract_composed_id(args) {
                    format!("📖 Write Task: {id}")
                } else {
                    "📖 Write Task".to_string()
                }
            }
            "read_specification" => {
                if let Some(id) = extract_composed_id(args) {
                    format!("📖 Read Specification: {id}")
                } else {
                    "📖 Read Specification".to_string()
                }
            }
            "write_specification" => {
                if let Some(id) = extract_composed_id(args) {
                    format!("📖 Write Specification: {id}")
                } else {
                    "📖 Write Specification".to_string()
                }
            }
            "read_blueprint" => {
                if let Some(id) = extract_composed_id(args) {
                    format!("📖 Read Blueprint: {id}")
                } else {
                    "📖 Read Blueprint".to_string()
                }
            }
            "write_blueprint" => {
                if let Some(id) = extract_composed_id(args) {
                    format!("📖 Write Blueprint: {id}")
                } else {
                    "📖 Write Blueprint".to_string()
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
            "verify_ears" => {
                if let Some(id) = extract_composed_id(args) {
                    format!("🛡 Verify EARS: {id}")
                } else if let Some(path) = args.and_then(|p| p.get("path")).and_then(|s| s.as_str())
                {
                    let file_name = std::path::Path::new(path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(path);
                    if !file_name.is_empty() {
                        format!("🛡 Verify EARS: {file_name}")
                    } else {
                        "🛡 Verify EARS".to_string()
                    }
                } else {
                    "🛡 Verify EARS".to_string()
                }
            }
            "verify_bdd" => {
                if let Some(id) = extract_composed_id(args) {
                    format!("🛡 Verify BDD: {id}")
                } else if let Some(path) = args.and_then(|p| p.get("path")).and_then(|s| s.as_str())
                {
                    let file_name = std::path::Path::new(path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(path);
                    if !file_name.is_empty() {
                        format!("🛡 Verify BDD: {file_name}")
                    } else {
                        "🛡 Verify BDD".to_string()
                    }
                } else {
                    "🛡 Verify BDD".to_string()
                }
            }
            "verify_mutation" => "🛡 Verify Mutation".to_string(),
            "run_quality_gates" => "🛡 Run Quality Gates".to_string(),
            _ => format!("⚡ Furnace: {tool}"),
        }
    } else {
        format!("⚡ MCP ({server}): {tool}")
    }
}

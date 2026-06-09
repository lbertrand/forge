use crate::tools::{tool_error, tool_result};

pub fn handle_read_specification(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
    scope: Option<String>,
) -> serde_json::Value {
    let Some(spec_id) = arguments["specification_id"].as_str() else {
        return tool_error("Missing required parameter: specification_id");
    };
    match forge_core::registry::read_specification(project_root, spec_id, scope.as_deref()) {
        Ok(content) => tool_result(content),
        Err(e) => tool_error(format!("Error reading spec {}: {}", spec_id, e)),
    }
}

pub fn handle_write_specification(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
) -> serde_json::Value {
    let Some(spec_id) = arguments["specification_id"].as_str() else {
        return tool_error("Missing required parameter: specification_id");
    };
    let Some(content) = arguments["content"].as_str() else {
        return tool_error("Missing required parameter: content");
    };
    match forge_core::registry::write_specification(project_root, spec_id, content) {
        Ok(_) => tool_result(format!("Specification {} updated", spec_id)),
        Err(e) => tool_error(format!("Error writing spec {}: {}", spec_id, e)),
    }
}

pub fn handle_read_blueprint(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
) -> serde_json::Value {
    let Some(spec_id) = arguments["specification_id"].as_str() else {
        return tool_error("Missing required parameter: specification_id");
    };
    let Some(bp_id) = arguments["blueprint_id"].as_str() else {
        return tool_error("Missing required parameter: blueprint_id");
    };
    let bp_path = project_root
        .join("forge/registry/specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id)
        .join("blueprint.md");
    match std::fs::read_to_string(&bp_path) {
        Ok(content) => tool_result(content),
        Err(e) => tool_error(format!("Error reading blueprint {}: {}", bp_id, e)),
    }
}

pub fn handle_write_blueprint(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
) -> serde_json::Value {
    let Some(spec_id) = arguments["specification_id"].as_str() else {
        return tool_error("Missing required parameter: specification_id");
    };
    let Some(bp_id) = arguments["blueprint_id"].as_str() else {
        return tool_error("Missing required parameter: blueprint_id");
    };
    let Some(content) = arguments["content"].as_str() else {
        return tool_error("Missing required parameter: content");
    };
    match forge_core::registry::write_blueprint(project_root, spec_id, bp_id, content) {
        Ok(_) => tool_result(format!("Blueprint doc {} updated", bp_id)),
        Err(e) => tool_error(format!("Error writing blueprint doc {}: {}", bp_id, e)),
    }
}

pub fn handle_read_task_definition(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
) -> serde_json::Value {
    let Some(spec_id) = arguments["specification_id"].as_str() else {
        return tool_error("Missing required parameter: specification_id");
    };
    let Some(bp_id) = arguments["blueprint_id"].as_str() else {
        return tool_error("Missing required parameter: blueprint_id");
    };
    let Some(task_id) = arguments["task_id"].as_str() else {
        return tool_error("Missing required parameter: task_id");
    };

    match forge_core::registry::read_task_definition(project_root, spec_id, bp_id, task_id) {
        Ok(content) => tool_result(content),
        Err(e) => tool_error(format!("Error reading task {}: {}", task_id, e)),
    }
}

pub fn handle_write_task_definition(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
) -> serde_json::Value {
    let Some(spec_id) = arguments["specification_id"].as_str() else {
        return tool_error("Missing required parameter: specification_id");
    };
    let Some(bp_id) = arguments["blueprint_id"].as_str() else {
        return tool_error("Missing required parameter: blueprint_id");
    };
    let Some(task_id) = arguments["task_id"].as_str() else {
        return tool_error("Missing required parameter: task_id");
    };
    let Some(content) = arguments["content"].as_str() else {
        return tool_error("Missing required parameter: content");
    };

    match forge_core::registry::write_task_definition(
        project_root,
        spec_id,
        bp_id,
        task_id,
        content,
    ) {
        Ok(_) => {
            let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);
            tool_result(format!("Task {} updated", global_id))
        }
        Err(e) => tool_error(format!("Error writing task {}: {}", task_id, e)),
    }
}

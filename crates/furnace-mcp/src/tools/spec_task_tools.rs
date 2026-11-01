use crate::tools::{tool_error, tool_result};
use forge_core::pure::identity::{FacilityIdentity, IdentityError};

fn map_identity_err(e: IdentityError) -> String {
    match e {
        IdentityError::MissingSpecificationId => {
            "Missing required parameter: specification_id".to_string()
        }
        IdentityError::MissingBlueprintId => "Missing required parameter: blueprint_id".to_string(),
        IdentityError::MissingTaskId => "Missing required parameter: task_id".to_string(),
        IdentityError::MissingBlueprintAndTaskId => {
            "Missing required parameter: blueprint_id".to_string()
        }
        _ => e.to_string(),
    }
}

pub fn handle_read_specification(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
    scope: Option<String>,
) -> serde_json::Value {
    let identity = match FacilityIdentity::from_json(arguments) {
        Ok(id) => id,
        Err(e) => return tool_error(map_identity_err(e)),
    };
    let spec_id = match identity.validate_specification() {
        Ok(s) => s,
        Err(e) => return tool_error(map_identity_err(e)),
    };
    match forge_core::registry::read_specification(project_root, spec_id, scope.as_deref()) {
        Ok(content) => tool_result(content),
        Err(e) => tool_error(format!("Error reading spec {spec_id}: {e}")),
    }
}

pub fn handle_write_specification(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
) -> serde_json::Value {
    let identity = match FacilityIdentity::from_json(arguments) {
        Ok(id) => id,
        Err(e) => return tool_error(map_identity_err(e)),
    };
    let spec_id = match identity.validate_specification() {
        Ok(s) => s,
        Err(e) => return tool_error(map_identity_err(e)),
    };
    let Some(content) = arguments["content"].as_str() else {
        return tool_error("Missing required parameter: content");
    };
    match forge_core::registry::write_specification(project_root, spec_id, content) {
        Ok(()) => tool_result(format!("Specification {spec_id} updated")),
        Err(e) => tool_error(format!("Error writing spec {spec_id}: {e}")),
    }
}

pub fn handle_read_blueprint(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
) -> serde_json::Value {
    let identity = match FacilityIdentity::from_json(arguments) {
        Ok(id) => id,
        Err(e) => return tool_error(map_identity_err(e)),
    };
    let (_spec_id, bp_id) = match identity.validate_blueprint() {
        Ok(ids) => ids,
        Err(e) => return tool_error(map_identity_err(e)),
    };
    let bp_path = identity.to_workspace_path(project_root);
    match std::fs::read_to_string(&bp_path) {
        Ok(content) => tool_result(content),
        Err(e) => tool_error(format!("Error reading blueprint {bp_id}: {e}")),
    }
}

pub fn handle_write_blueprint(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
) -> serde_json::Value {
    let identity = match FacilityIdentity::from_json(arguments) {
        Ok(id) => id,
        Err(e) => return tool_error(map_identity_err(e)),
    };
    let (spec_id, bp_id) = match identity.validate_blueprint() {
        Ok(ids) => ids,
        Err(e) => return tool_error(map_identity_err(e)),
    };
    let Some(content) = arguments["content"].as_str() else {
        return tool_error("Missing required parameter: content");
    };
    match forge_core::registry::write_blueprint(project_root, spec_id, bp_id, content) {
        Ok(()) => tool_result(format!("Blueprint doc {bp_id} updated")),
        Err(e) => tool_error(format!("Error writing blueprint doc {bp_id}: {e}")),
    }
}

pub fn handle_read_task_definition(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
) -> serde_json::Value {
    let identity = match FacilityIdentity::from_json(arguments) {
        Ok(id) => id,
        Err(e) => return tool_error(map_identity_err(e)),
    };
    let (spec_id, bp_id, task_id) = match identity.validate_task() {
        Ok(ids) => ids,
        Err(e) => return tool_error(map_identity_err(e)),
    };

    match forge_core::registry::read_task_definition(project_root, spec_id, bp_id, task_id) {
        Ok(content) => tool_result(content),
        Err(e) => tool_error(format!("Error reading task {task_id}: {e}")),
    }
}

pub fn handle_write_task_definition(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
) -> serde_json::Value {
    let identity = match FacilityIdentity::from_json(arguments) {
        Ok(id) => id,
        Err(e) => return tool_error(map_identity_err(e)),
    };
    let (spec_id, bp_id, task_id) = match identity.validate_task() {
        Ok(ids) => ids,
        Err(e) => return tool_error(map_identity_err(e)),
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
        Ok(()) => {
            let canonical_id = identity.to_canonical_id();
            tool_result(format!("Task {canonical_id} updated"))
        }
        Err(e) => tool_error(format!("Error writing task {task_id}: {e}")),
    }
}

use crate::tools;

use std::path::Path;

pub fn list_tools() -> serde_json::Value {
    tools::list_tools()
}

pub async fn call_tool(
    name: &str,
    arguments: &serde_json::Value,
    project_root: &Path,
) -> serde_json::Value {
    tools::call_tool(name, arguments, project_root).await
}

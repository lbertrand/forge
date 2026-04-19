use forge_core::registry;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn generate_crisis_dashboard(
    project_root: &Path,
    workspace_path: &Path,
    task: &registry::Task,
    pulse: &registry::TaskPulse,
    global_id: &str,
) -> anyhow::Result<PathBuf> {
    let crisis_dir = project_root.join("forge/.runtime/crisis");
    std::fs::create_dir_all(&crisis_dir)?;
    let dashboard_path = crisis_dir.join(format!("{}.md", global_id));
    let mut content = format!("# CRISIS DASHBOARD: TASK {}\n\n", global_id);
    let failure_count = pulse.context.as_ref().map(|c| c.failure_count).unwrap_or(0);

    content.push_str(&format!(
        "## Status: STUCK ({} failures)\n\n",
        failure_count
    ));
    content.push_str(&format!("## Title: {}\n\n", task.title));

    content.push_str("## Dependency Analysis\n");
    content.push_str(&format!("- **Depends on:** {:?}\n", task.depends_on));
    content.push_str(&format!("- **Blocks:** {:?}\n\n", task.blocks));

    content.push_str("## Current Implementation State\n");
    let status_output = Command::new("git")
        .arg("-C")
        .arg(workspace_path)
        .args(["status", "--porcelain"])
        .output();

    if let Ok(output) = status_output {
        content.push_str("### Untracked / Modified Files\n```text\n");
        content.push_str(&String::from_utf8_lossy(&output.stdout));
        content.push_str("```\n\n");
    }

    content.push_str("## Error History\n");
    if let Some(error_val) = pulse
        .context
        .as_ref()
        .and_then(|c| c.extra.get("last_error"))
        && let Ok(error) = serde_json::from_value::<registry::ErrorContext>(error_val.clone())
    {
        content.push_str(&format!(
            "- **Last Error (Agent: {}):** {}\n",
            error.agent, error.message
        ));
    }

    content.push_str("\n## Verification Check\n");
    content.push_str("- [ ] Logic consistent with Sxxxx?\n");
    content.push_str("- [ ] EARS Requirements satisfiable?\n");
    content.push_str("- [ ] Infrastructure blockers?\n");

    std::fs::write(&dashboard_path, content)?;
    Ok(dashboard_path)
}

use anyhow::{Result, anyhow};
use forge_core::registry::Task;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

pub fn sort_approved_tasks(
    approved_tasks: &[String],
    all_tasks: &HashMap<String, (Task, PathBuf)>,
) -> Result<Vec<String>> {
    let mut sorted_tasks = Vec::new();
    let mut visited = HashSet::new();
    let mut processing = HashSet::new();

    for id in approved_tasks {
        visit(
            id,
            all_tasks,
            approved_tasks,
            &mut sorted_tasks,
            &mut visited,
            &mut processing,
        )?;
    }

    Ok(sorted_tasks)
}

fn visit(
    id: &str,
    all_tasks: &HashMap<String, (Task, PathBuf)>,
    approved_tasks: &[String],
    sorted_tasks: &mut Vec<String>,
    visited: &mut HashSet<String>,
    processing: &mut HashSet<String>,
) -> Result<()> {
    if processing.contains(id) {
        return Err(anyhow!("Dependency cycle detected involving {}", id));
    }
    if visited.contains(id) {
        return Ok(());
    }

    processing.insert(id.to_string());

    if let Some((task, _)) = all_tasks.get(id) {
        for dep_id in &task.depends_on {
            let matching_global_ids: Vec<String> = all_tasks
                .keys()
                .filter(|k| *k == dep_id || k.ends_with(&format!("-{}", dep_id)))
                .cloned()
                .collect();

            if matching_global_ids.is_empty() {
                return Err(anyhow!("Task {} depends on missing task {}", id, dep_id));
            }

            visit(
                &matching_global_ids[0],
                all_tasks,
                approved_tasks,
                sorted_tasks,
                visited,
                processing,
            )?;
        }
    }

    processing.remove(id);
    visited.insert(id.to_string());

    if approved_tasks.contains(&id.to_string()) {
        sorted_tasks.push(id.to_string());
    }
    Ok(())
}

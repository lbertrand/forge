use crate::registry::Task;
use anyhow::{Result, anyhow};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// Topologically sorts approved tasks so that a task's dependencies always merge before it.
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
        // Enforce Local-Only Dependencies (RE-9, RE-25)
        // Extract the Specification-Blueprint prefix (e.g., S0001-B001-) from the current task's ID
        let prefix = if let Some(last_dash) = id.rfind('-') {
            &id[..=last_dash]
        } else {
            ""
        };

        for dep_id in &task.depends_on {
            // If the dependency is already a global ID (contains at least two dashes), use it as is.
            // Otherwise, treat it as a local task ID and prefix it with the current spec/blueprint.
            let resolved_id = if dep_id.chars().filter(|&c| c == '-').count() >= 2 {
                dep_id.to_string()
            } else {
                format!("{}{}", prefix, dep_id)
            };

            if !all_tasks.contains_key(&resolved_id) {
                return Err(anyhow!(
                    "Task {} depends on missing task {} (Expected: {})",
                    id,
                    dep_id,
                    resolved_id
                ));
            }

            visit(
                &resolved_id,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::Task;

    #[test]
    fn test_sort_approved_tasks_basic() {
        let mut all_tasks = HashMap::new();
        let t1 = Task {
            id: "T1".to_string(),
            ..Default::default()
        };
        let t2 = Task {
            id: "T2".to_string(),
            depends_on: vec!["T1".to_string()],
            ..Default::default()
        };
        all_tasks.insert("S0001-B001-T1".to_string(), (t1, PathBuf::from("T1.md")));
        all_tasks.insert("S0001-B001-T2".to_string(), (t2, PathBuf::from("T2.md")));

        let approved = vec!["S0001-B001-T2".to_string(), "S0001-B001-T1".to_string()];
        let sorted = sort_approved_tasks(&approved, &all_tasks).unwrap();
        assert_eq!(
            sorted,
            vec!["S0001-B001-T1".to_string(), "S0001-B001-T2".to_string()]
        );
    }

    #[test]
    fn test_sort_approved_tasks_cycle() {
        let mut all_tasks = HashMap::new();
        let t1 = Task {
            id: "T1".to_string(),
            depends_on: vec!["T2".to_string()],
            ..Default::default()
        };
        let t2 = Task {
            id: "T2".to_string(),
            depends_on: vec!["T1".to_string()],
            ..Default::default()
        };
        all_tasks.insert("S0001-B001-T1".to_string(), (t1, PathBuf::from("T1.md")));
        all_tasks.insert("S0001-B001-T2".to_string(), (t2, PathBuf::from("T2.md")));

        let approved = vec!["S0001-B001-T1".to_string()];
        let res = sort_approved_tasks(&approved, &all_tasks);
        assert!(res.is_err());
        assert!(res.unwrap_err().to_string().contains("cycle"));
    }

    #[test]
    fn test_sort_approved_tasks_missing() {
        let mut all_tasks = HashMap::new();
        let t1 = Task {
            id: "T1".to_string(),
            depends_on: vec!["MISSING".to_string()],
            ..Default::default()
        };
        all_tasks.insert("S0001-B001-T1".to_string(), (t1, PathBuf::from("T1.md")));

        let approved = vec!["S0001-B001-T1".to_string()];
        let res = sort_approved_tasks(&approved, &all_tasks);
        assert!(res.is_err());
        assert!(res.unwrap_err().to_string().contains("missing task"));
    }

    #[test]
    fn test_visit_already_visited() {
        let all_tasks = HashMap::new();
        let mut sorted = Vec::new();
        let mut visited = HashSet::new();
        let mut processing = HashSet::new();

        visited.insert("S0001-B001-T1".to_string());

        // Should return early and Ok
        let res = visit(
            "S0001-B001-T1",
            &all_tasks,
            &[],
            &mut sorted,
            &mut visited,
            &mut processing,
        );
        assert!(res.is_ok());
        assert!(sorted.is_empty());
    }
}

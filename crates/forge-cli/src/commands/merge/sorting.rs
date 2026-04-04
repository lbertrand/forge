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

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::registry::Task;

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
        all_tasks.insert("T1".to_string(), (t1, PathBuf::from("T1.json")));
        all_tasks.insert("T2".to_string(), (t2, PathBuf::from("T2.json")));

        let approved = vec!["T2".to_string(), "T1".to_string()];
        let sorted = sort_approved_tasks(&approved, &all_tasks).unwrap();
        assert_eq!(sorted, vec!["T1".to_string(), "T2".to_string()]);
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
        all_tasks.insert("T1".to_string(), (t1, PathBuf::from("T1.json")));
        all_tasks.insert("T2".to_string(), (t2, PathBuf::from("T2.json")));

        let approved = vec!["T1".to_string()];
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
        all_tasks.insert("T1".to_string(), (t1, PathBuf::from("T1.json")));

        let approved = vec!["T1".to_string()];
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

        visited.insert("T1".to_string());

        // Should return early and Ok
        let res = visit(
            "T1",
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

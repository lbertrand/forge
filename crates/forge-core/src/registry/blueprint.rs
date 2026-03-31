use crate::pure::graph_solver::StatusEngine;
use crate::pure::task_machine::{BlueprintStatus, TaskStatus};
use crate::registry::task::read_task;
use crate::registry::utils::read_registry;
use crate::transaction::AtomicTransaction;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Blueprint {
    pub id: String,
    pub title: String,
    pub specification: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<BlueprintStatus>,
    #[serde(default, skip_serializing)]
    pub tasks: Vec<String>,
}

impl Blueprint {
    pub fn compute_status(&self, path: &Path) -> Result<BlueprintStatus> {
        // DRAFT and PROPOSED are hard administrative locks
        if let Some(status) = self.status
            && (status == BlueprintStatus::Draft || status == BlueprintStatus::Proposed)
        {
            return Ok(status);
        }

        let mut task_statuses = std::collections::HashMap::new();
        if let Some(parent) = path.parent() {
            let tasks_dir = parent.join("tasks");
            if tasks_dir.is_dir() {
                for entry in std::fs::read_dir(tasks_dir)? {
                    let entry = entry?;
                    let path = entry.path();
                    if path.is_file() {
                        let ext = path.extension().and_then(|s| s.to_str());
                        if ext == Some("json") || ext == Some("toon") {
                            if let Some(file_stem) = path.file_stem().and_then(|s| s.to_str()) {
                                // If toon exists, it takes precedence. 
                                // We'll overwrite JSON if we see TOON later, or skip JSON if we already saw TOON.
                                let is_toon = ext == Some("toon");
                                if is_toon || !task_statuses.contains_key(file_stem) {
                                    if let Ok(task) = read_task(&path) {
                                        task_statuses.insert(file_stem.to_string(), task.status);
                                    } else {
                                        task_statuses.insert(file_stem.to_string(), TaskStatus::Stuck);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        let statuses: Vec<TaskStatus> = task_statuses.into_values().collect();
        Ok(StatusEngine::compute_blueprint_status(
            &statuses,
            self.status,
        ))
    }
}

pub fn read_blueprint(path: &Path) -> Result<Blueprint> {
    let mut blueprint: Blueprint = read_registry(path)?;

    // Dynamically discover tasks
    if let Some(parent) = path.parent() {
        let tasks_dir = parent.join("tasks");
        if tasks_dir.is_dir() {
            let mut tasks = std::collections::HashSet::new();
            for entry in std::fs::read_dir(tasks_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.is_file() {
                    let ext = path.extension().and_then(|s| s.to_str());
                    if (ext == Some("json") || ext == Some("toon"))
                        && let Some(file_stem) = path.file_stem().and_then(|s| s.to_str())
                    {
                        tasks.insert(file_stem.to_string());
                    }
                }
            }
            let mut sorted_tasks: Vec<String> = tasks.into_iter().collect();
            sorted_tasks.sort();
            blueprint.tasks = sorted_tasks;
        }
    }

    Ok(blueprint)
}

pub fn write_blueprint(path: &Path, blueprint: &Blueprint) -> Result<()> {
    let tx = AtomicTransaction::new(path);
    tx.execute(|b: &mut Blueprint| {
        *b = blueprint.clone();
        Ok(())
    })
}

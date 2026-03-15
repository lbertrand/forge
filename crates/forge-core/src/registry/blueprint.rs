use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;
use crate::pure::graph_solver::StatusEngine;
use crate::pure::task_machine::{BlueprintStatus, TaskStatus};
use crate::registry::task::read_task;
use crate::registry::utils::read_json;
use crate::transaction::AtomicTransaction;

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
        if let Some(status) = self.status {
            if status == BlueprintStatus::Draft || status == BlueprintStatus::Proposed {
                return Ok(status);
            }
        }

        let mut task_statuses = Vec::new();
        if let Some(parent) = path.parent() {
            let tasks_dir = parent.join("tasks");
            if tasks_dir.is_dir() {
                for entry in std::fs::read_dir(tasks_dir)? {
                    let entry = entry?;
                    let path = entry.path();
                    if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("json") {
                        if let Ok(task) = read_task(&path) {
                            task_statuses.push(task.status);
                        } else {
                            task_statuses.push(TaskStatus::Stuck);
                        }
                    }
                }
            }
        }

        Ok(StatusEngine::compute_blueprint_status(
            &task_statuses,
            self.status,
        ))
    }
}

pub fn read_blueprint(path: &Path) -> Result<Blueprint> {
    let mut blueprint: Blueprint = read_json(path)?;

    // Dynamically discover tasks
    if let Some(parent) = path.parent() {
        let tasks_dir = parent.join("tasks");
        if tasks_dir.is_dir() {
            let mut tasks = Vec::new();
            for entry in std::fs::read_dir(tasks_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.is_file()
                    && path.extension().and_then(|s| s.to_str()) == Some("json")
                    && let Some(file_stem) = path.file_stem().and_then(|s| s.to_str())
                {
                    tasks.push(file_stem.to_string());
                }
            }
            tasks.sort();
            blueprint.tasks = tasks;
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

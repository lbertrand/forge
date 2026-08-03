use crate::pure::task_machine::TaskStatus;
use crate::registry::task::types::Task;
use crate::transaction::AtomicTransaction;
use crate::workspace::WorkspaceManager;
use anyhow::Result;
use std::path::Path;

pub fn read_task_definition(
    project_root: &Path,
    spec_id: &str,
    bp_id: &str,
    task_id: &str,
) -> Result<String> {
    let path = project_root
        .join("forge/registry/specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id)
        .join("tasks")
        .join(format!("{}.md", task_id));

    if !path.exists() {
        return Err(anyhow::anyhow!("Task definition not found at {:?}", path));
    }

    std::fs::read_to_string(path)
        .map_err(|e| anyhow::anyhow!("Error reading task definition: {}", e))
}

pub fn write_task_definition(
    project_root: &Path,
    spec_id: &str,
    bp_id: &str,
    task_id: &str,
    content: &str,
) -> Result<()> {
    let task_dir = project_root
        .join("forge/registry/specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id)
        .join("tasks");

    std::fs::create_dir_all(&task_dir)?;
    let path = task_dir.join(format!("{}.md", task_id));

    std::fs::write(path, content)
        .map_err(|e| anyhow::anyhow!("Error writing task definition: {}", e))
}

pub fn read_task(path: &Path) -> Result<Task> {
    read_task_ext(path, None)
}

pub fn read_task_ext(
    path: &Path,
    manifest: Option<&crate::registry::manifest::Manifest>,
) -> Result<Task> {
    let content = std::fs::read_to_string(path)?;

    // Only support Markdown (S0012-B001-T09)
    let task_result = Task::from_markdown(&content);
    let mut task = match task_result {
        Ok(t) if !t.id.is_empty() || !t.title.is_empty() => t,
        _ => {
            return Err(anyhow::anyhow!(
                "Invalid task format at {:?}: Missing ID and Title",
                path
            ));
        }
    };

    // Infer specification and blueprint from path if missing
    if task.specification.is_empty() || task.blueprint.is_empty() {
        crate::pure::task_markdown::infer_task_identifiers(&mut task, path);
    }

    // Compute runtime fields from pulse state or manifest (Source of Truth).
    if let Some(root) = WorkspaceManager::find_forge_root_from(path) {
        let global_id = format!("{}-{}-{}", task.specification, task.blueprint, task.id);
        task.status = crate::registry::get_task_status_ext(path, &global_id, manifest);

        populate_task_metadata_from_manifest(&mut task, &root, manifest);
    }

    Ok(task)
}

fn populate_task_metadata_from_manifest(
    task: &mut Task,
    root: &Path,
    manifest: Option<&crate::registry::manifest::Manifest>,
) {
    let global_id = format!("{}-{}-{}", task.specification, task.blueprint, task.id);

    if let Some(m) = manifest {
        for spec in &m.specifications {
            if spec.id == task.specification {
                for bp in &spec.blueprints {
                    if bp.id == task.blueprint {
                        for task_entry in &bp.tasks {
                            if task_entry.id == task.id {
                                if task.depends_on.is_empty() {
                                    task.depends_on = task_entry.depends_on.clone();
                                }
                                if task.blocks.is_empty() {
                                    task.blocks = task_entry.blocks.clone();
                                }
                                return;
                            }
                        }
                    }
                }
            }
        }
    } else {
        let manifest_path = root.join("forge/registry/manifest.json");
        if !manifest_path.exists() {
            return;
        }
        if let Ok(m) = crate::registry::read_manifest(&manifest_path, Some(&global_id)) {
            for spec in &m.specifications {
                if spec.id == task.specification {
                    for bp in &spec.blueprints {
                        if bp.id == task.blueprint {
                            for task_entry in &bp.tasks {
                                if task_entry.id == task.id {
                                    if task.depends_on.is_empty() {
                                        task.depends_on = task_entry.depends_on.clone();
                                    }
                                    if task.blocks.is_empty() {
                                        task.blocks = task_entry.blocks.clone();
                                    }
                                    return;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn write_task(path: &Path, task: &Task, global_id: Option<&str>) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    // Referential Integrity (S0012 2.6, T03)
    if task.blocks.contains(&task.id) {
        return Err(anyhow::anyhow!("SELF_REFERENCE"));
    }

    let mut deps = task.depends_on.clone();
    deps.sort();
    let original_len = deps.len();
    deps.dedup();
    if deps.len() != original_len {
        return Err(anyhow::anyhow!("DUPLICATE_DEPENDENCY"));
    }

    if let Some(parent) = path.parent() {
        for dep_id in &task.depends_on {
            let dep_path_md = parent.join(format!("{}.md", dep_id));
            if !dep_path_md.exists() {
                return Err(anyhow::anyhow!("DANGLING_REFERENCE: {}", dep_id));
            }
        }
    }

    // Write Task File (Markdown Only - S0012-B001-T09)
    let content = task.to_markdown();
    std::fs::write(path, content)?;

    // Update Manifest Ledger (T09)
    sync_task_to_manifest(path, task, true, global_id)?;

    Ok(())
}

fn sync_task_to_manifest(
    path: &Path,
    task: &Task,
    update_dependencies: bool,
    global_id: Option<&str>,
) -> Result<()> {
    let mut task = task.clone();

    // Infer IDs from path if missing (T09)
    if task.specification.is_empty() || task.blueprint.is_empty() {
        let mut current = path;
        let mut b_id = String::new();
        let mut s_id = String::new();

        while let Some(parent) = current.parent() {
            if let Some(grandparent) = parent.parent() {
                if grandparent.ends_with("blueprints") {
                    b_id = parent
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_string();
                } else if let Some(greatgrandparent) = grandparent.parent()
                    && greatgrandparent.ends_with("specifications")
                {
                    s_id = grandparent
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_string();
                }
            }
            current = parent;
        }

        if task.specification.is_empty() {
            task.specification = s_id;
        }
        if task.blueprint.is_empty() {
            task.blueprint = b_id;
        }
    }

    if let Some(root) = WorkspaceManager::find_forge_root_from(path) {
        let manifest_path = root.join("forge/registry/manifest.json");
        if manifest_path.exists() {
            // Ensure migration trace is recorded before transaction if needed
            let _ = crate::registry::read_manifest(&manifest_path, global_id);

            let tx = AtomicTransaction::new(&manifest_path);
            tx.execute(|m: &mut crate::registry::manifest::Manifest| {
                for spec in &mut m.specifications {
                    if spec.id == task.specification {
                        for bp in &mut spec.blueprints {
                            if bp.id == task.blueprint {
                                for task_entry in &mut bp.tasks {
                                    if task_entry.id == task.id {
                                        if update_dependencies {
                                            task_entry.depends_on = task.depends_on.clone();
                                            task_entry.blocks = task.blocks.clone();
                                        }
                                        task_entry.title = task.title.clone();
                                        return Ok(());
                                    }
                                }

                                // If task entry doesn't exist, create it (e.g. new task)
                                bp.tasks.push(crate::registry::manifest::TaskEntry {
                                    id: task.id.clone(),
                                    title: task.title.clone(),
                                    status: TaskStatus::Proposed,
                                    depends_on: if update_dependencies {
                                        task.depends_on.clone()
                                    } else {
                                        vec![]
                                    },
                                    blocks: if update_dependencies {
                                        task.blocks.clone()
                                    } else {
                                        vec![]
                                    },
                                    ..Default::default()
                                });
                                return Ok(());
                            }
                        }
                    }
                }
                Ok(())
            })?;
        }
    }
    Ok(())
}

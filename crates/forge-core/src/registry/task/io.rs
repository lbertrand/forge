use crate::pure::task_machine::TaskStatus;
use crate::registry::migration::get_migration_engine;
use crate::registry::task::types::Task;
use crate::transaction::AtomicTransaction;
use crate::workspace::WorkspaceManager;
use anyhow::Result;
use std::path::Path;

impl Task {
    pub fn from_markdown(content: &str) -> Result<Self> {
        let mut task = Task::default();
        let mut current_section = "";

        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            if let Some(metadata) = trimmed.strip_prefix("<!-- FORGE_METADATA:") {
                if let Some(end_pos) = metadata.find("-->") {
                    let json_str = metadata[..end_pos].trim();
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str) {
                        // Apply migrations
                        let engine = get_migration_engine();
                        let migrated_val = engine.migrate(val)?;

                        if let Some(obj) = migrated_val.as_object() {
                            for (k, v) in obj {
                                match k.as_str() {
                                    "id" => task.id = v.as_str().unwrap_or("").to_string(),
                                    "blueprint" => {
                                        task.blueprint = v.as_str().unwrap_or("").to_string()
                                    }
                                    "specification" => {
                                        task.specification = v.as_str().unwrap_or("").to_string()
                                    }
                                    "schema_version" => {
                                        task.schema_version =
                                            v.as_u64().map(|x| x as u32).unwrap_or(0)
                                    }
                                    "depends_on" => {
                                        task.depends_on = v
                                            .as_array()
                                            .map(|a| {
                                                a.iter()
                                                    .filter_map(|x| {
                                                        x.as_str().map(|s| s.to_string())
                                                    })
                                                    .collect()
                                            })
                                            .unwrap_or_default();
                                    }
                                    "blocks" => {
                                        task.blocks = v
                                            .as_array()
                                            .map(|a| {
                                                a.iter()
                                                    .filter_map(|x| {
                                                        x.as_str().map(|s| s.to_string())
                                                    })
                                                    .collect()
                                            })
                                            .unwrap_or_default();
                                    }
                                    _ => {
                                        task.extra.insert(k.clone(), v.clone());
                                    }
                                }
                            }
                        }
                    }
                }
                continue;
            }

            if let Some(header) = trimmed.strip_prefix("# ") {
                if let Some(pos) = header.find(':') {
                    task.id = header[..pos].trim().to_string();
                    task.title = header[pos + 1..].trim().to_string();
                } else {
                    task.title = header.trim().to_string();
                }
            } else if let Some(stripped) = trimmed.strip_prefix("## ") {
                let section = stripped.to_lowercase();
                if section.contains("ears requirements") {
                    current_section = "ears";
                } else if section.contains("bdd scenarios") {
                    current_section = "bdd";
                } else {
                    current_section = "";
                }
            } else if let Some(stripped) = trimmed.strip_prefix("- ") {
                let item = stripped.to_string();
                match current_section {
                    "ears" => task.ears_requirements.push(item),
                    "bdd" => task.bdd_scenarios.push(item),
                    _ => {}
                }
            }
        }

        Ok(task)
    }

    pub fn to_markdown(&self) -> String {
        let mut md = format!("# {}: {}\n", self.id, self.title);

        // Metadata block (T09)
        let mut metadata = self.extra.clone();
        if !self.depends_on.is_empty() {
            metadata.insert(
                "depends_on".to_string(),
                serde_json::to_value(&self.depends_on).unwrap(),
            );
        }
        if !self.blocks.is_empty() {
            metadata.insert(
                "blocks".to_string(),
                serde_json::to_value(&self.blocks).unwrap(),
            );
        }
        if !self.specification.is_empty() {
            metadata.insert(
                "specification".to_string(),
                serde_json::to_value(&self.specification).unwrap(),
            );
        }
        if !self.blueprint.is_empty() {
            metadata.insert(
                "blueprint".to_string(),
                serde_json::to_value(&self.blueprint).unwrap(),
            );
        }
        if self.schema_version > 0 {
            metadata.insert(
                "schema_version".to_string(),
                serde_json::to_value(self.schema_version).unwrap(),
            );
        }

        if !metadata.is_empty() {
            md.push_str(&format!(
                "\n<!-- FORGE_METADATA: {} -->\n",
                serde_json::to_string(&metadata).unwrap()
            ));
        }

        md.push_str("\n## 1. EARS REQUIREMENTS\n");
        for req in &self.ears_requirements {
            md.push_str(&format!("- {}\n", req));
        }

        md.push_str("\n## 2. BDD SCENARIOS\n");
        for scenario in &self.bdd_scenarios {
            md.push_str(&format!("- {}\n", scenario));
        }

        md
    }
}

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
        infer_task_identifiers(&mut task, path);
    }

    // Compute runtime fields from pulse state or manifest (Source of Truth).
    if let Some(root) = WorkspaceManager::find_forge_root_from(path) {
        let global_id = format!("{}-{}-{}", task.specification, task.blueprint, task.id);
        task.status = crate::registry::get_task_status_ext(path, &global_id, manifest);

        populate_task_metadata_from_manifest(&mut task, &root, manifest);
    }

    Ok(task)
}

fn infer_task_identifiers(task: &mut Task, path: &Path) {
    let mut current = path;
    let mut t_id = String::new();
    let mut b_id = String::new();
    let mut s_id = String::new();

    // Path: .../specifications/<S>/blueprints/<B>/tasks/<T>.md
    let mut in_standard_hierarchy = false;
    while let Some(parent) = current.parent() {
        if parent.ends_with("tasks") {
            in_standard_hierarchy = true;
        } else if let Some(grandparent) = parent.parent() {
            if grandparent.ends_with("blueprints") {
                // parent is <B>/
                if b_id.is_empty() {
                    b_id = parent
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_string();
                }
            } else if let Some(greatgrandparent) = grandparent.parent()
                && greatgrandparent.ends_with("specifications")
            {
                // grandparent is <S>/
                if s_id.is_empty() {
                    s_id = grandparent
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_string();
                }
            }
        }
        current = parent;
    }

    if in_standard_hierarchy && let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
        t_id = stem.to_string();
    }

    if task.specification.is_empty() {
        task.specification = s_id;
    }
    if task.blueprint.is_empty() {
        task.blueprint = b_id;
    }
    if task.id.is_empty() {
        task.id = t_id;
    }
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

use crate::registry::task::{read_task, write_task};
use anyhow::Result;
use std::path::Path;
use walkdir::WalkDir;

/// Migrates all Txxx.json files in the hierarchy to Txxx.md format.
/// This is a one-time migration utility (S0012-B001-T09).
pub fn migrate_all_tasks(forge_root: &Path) -> Result<()> {
    let specs_dir = forge_root.join("forge/registry/specifications");
    if !specs_dir.exists() {
        return Ok(());
    }

    for entry in WalkDir::new(&specs_dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("json"))
        .filter(|e| {
            e.path()
                .parent()
                .map(|p| p.ends_with("tasks"))
                .unwrap_or(false)
        })
    {
        let json_path = entry.path();

        // Read task (handles both JSON and Markdown, but here it will be JSON)
        let task = read_task(json_path)?;

        let md_path = json_path.with_extension("md");

        // global_id is needed for write_task to find the entry in manifest if needed,
        // but here we just want to write the file and sync.
        let global_id = format!("{}-{}-{}", task.specification, task.blueprint, task.id);
        write_task(&md_path, &task, Some(&global_id))?;

        // Remove legacy JSON
        std::fs::remove_file(json_path)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::manifest::{BlueprintEntry, Manifest, SpecificationEntry, TaskEntry};
    use crate::registry::task::Task;
    use tempfile::tempdir;

    #[test]
    fn test_migrate_all_tasks() {
        let temp = tempdir().unwrap();
        let root = temp.path();

        let task_dir = root.join("forge/registry/specifications/S1/blueprints/B1/tasks");
        std::fs::create_dir_all(&task_dir).unwrap();

        // Create manifest
        let manifest_path = root.join("forge/registry/manifest.json");
        let manifest = Manifest {
            specifications: vec![SpecificationEntry {
                id: "S1".to_string(),
                blueprints: vec![BlueprintEntry {
                    id: "B1".to_string(),
                    tasks: vec![TaskEntry {
                        id: "T1".to_string(),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };
        std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        // Create JSON task
        let json_path = task_dir.join("T1.json");
        let task = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            specification: "S1".to_string(),
            title: "T".to_string(),
            depends_on: vec!["T01".to_string()],
            ..Default::default()
        };
        std::fs::write(&json_path, serde_json::to_value(&task).unwrap().to_string()).unwrap();

        // Create T01.md so there is no dangling reference
        let t01_path = task_dir.join("T01.md");
        std::fs::write(&t01_path, "# T01: T01\n").unwrap();

        // Run migration
        migrate_all_tasks(root).unwrap();

        // Verify JSON is gone and MD exists
        assert!(!json_path.exists());
        let md_path = task_dir.join("T1.md");
        assert!(md_path.exists());

        // Verify manifest was updated (depends_on should be synced during write_task in migration)
        let updated_manifest: Manifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
        assert_eq!(
            updated_manifest.specifications[0].blueprints[0].tasks[0].depends_on,
            vec!["T01"]
        );
    }
}

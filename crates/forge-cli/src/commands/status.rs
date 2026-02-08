use anyhow::Result;
use std::path::PathBuf;
use forge_core::registry;

pub fn run(cwd: PathBuf) -> Result<()> {
    let manifest_path = cwd.join("forge/registry/manifest.json");
    let manifest = registry::read_manifest(&manifest_path)?;
    
    println!("Forge Status Report");
    println!("===================");
    println!("Project: {}", manifest.project);
    println!("Phase:   {}", manifest.status);
    println!();
    println!("Registry State:");
    for spec in manifest.specifications {
        println!("- [S{:0>4}] {}: {}", spec.id.replace("S", ""), spec.title, spec.status);
        if let Some(blueprint_id) = &spec.blueprint {
            let blueprint_path = cwd.join(format!("forge/registry/blueprints/{}/manifest.json", blueprint_id));
            if let Ok(blueprint) = registry::read_blueprint(&blueprint_path) {
                println!("  └─ Blueprint: {} ({})", blueprint.title, blueprint.status);
                for task_id in blueprint.tasks {
                    let task_path = cwd.join(format!("forge/registry/blueprints/{}/tasks/{}.json", blueprint_id, task_id));
                    if let Ok(task) = registry::read_task(&task_path) {
                        println!("     ├─ [Task] {}: {}", task.id, task.status);
                    } else {
                        println!("     ├─ [Task] {}: MISSING", task_id);
                    }
                }
            } else {
                println!("  └─ Blueprint: {} (MISSING)", blueprint_id);
            }
        }
    }
    
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use std::fs;

    #[test]
    fn test_run_status_success() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();
        
        let manifest_dir = path.join("forge/registry");
        fs::create_dir_all(&manifest_dir).unwrap();
        let manifest_content = r#"{
            "project": "Forge",
            "version": "0.1.0",
            "status": "IMPLEMENTATION",
            "specifications": [
                {
                    "id": "S0001",
                    "title": "Infrastructure",
                    "file": "forge/specifications/S0001.md",
                    "status": "APPROVED",
                    "blueprint": "B0001"
                }
            ]
        }"#;
        fs::write(manifest_dir.join("manifest.json"), manifest_content).unwrap();

        let blueprint_dir = path.join("forge/registry/blueprints/B0001");
        fs::create_dir_all(blueprint_dir.join("tasks")).unwrap();
        let blueprint_content = r#"{
            "id": "B0001",
            "title": "Infrastructure Blueprint",
            "specification": "S0001",
            "status": "APPROVED"
        }"#;
        fs::write(blueprint_dir.join("manifest.json"), blueprint_content).unwrap();

        let task_content = r#"{
            "id": "B0001-T01",
            "blueprint": "B0001",
            "title": "Test Task",
            "status": "COMPLETED",
            "depends_on": [],
            "blocks": [],
            "ears_requirements": []
        }"#;
        fs::write(blueprint_dir.join("tasks/B0001-T01.json"), task_content).unwrap();

        let result = run(path);
        assert!(result.is_ok());
    }

    #[test]
    fn test_run_status_missing_manifest() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();
        
        let result = run(path);
        assert!(result.is_err());
    }

    #[test]
    fn test_run_status_missing_blueprint() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();
        
        let manifest_dir = path.join("forge/registry");
        fs::create_dir_all(&manifest_dir).unwrap();
        let manifest_content = r#"{
            "project": "Forge",
            "version": "0.1.0",
            "status": "IMPLEMENTATION",
            "specifications": [
                {
                    "id": "S0001",
                    "title": "Infrastructure",
                    "file": "forge/specifications/S0001.md",
                    "status": "APPROVED",
                    "blueprint": "B0001"
                }
            ]
        }"#;
        fs::write(manifest_dir.join("manifest.json"), manifest_content).unwrap();

        let result = run(path);
        assert!(result.is_ok()); // Should still succeed but report MISSING
    }

    #[test]
    fn test_run_status_missing_task() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();
        
        let manifest_dir = path.join("forge/registry");
        fs::create_dir_all(&manifest_dir).unwrap();
        let manifest_content = r#"{
            "project": "Forge",
            "version": "0.1.0",
            "status": "IMPLEMENTATION",
            "specifications": [
                {
                    "id": "S0001",
                    "title": "Infrastructure",
                    "file": "forge/specifications/S0001.md",
                    "status": "APPROVED",
                    "blueprint": "B0001"
                }
            ]
        }"#;
        fs::write(manifest_dir.join("manifest.json"), manifest_content).unwrap();

        let blueprint_dir = path.join("forge/registry/blueprints/B0001");
        fs::create_dir_all(blueprint_dir.join("tasks")).unwrap();
        let blueprint_content = r#"{
            "id": "B0001",
            "title": "Infrastructure Blueprint",
            "specification": "S0001",
            "status": "APPROVED"
        }"#;
        fs::write(blueprint_dir.join("manifest.json"), blueprint_content).unwrap();

        // Create an invalid task file to trigger MISSING report
        fs::write(blueprint_dir.join("tasks/B0001-T01.json"), "invalid json").unwrap();

        let result = run(path);
        assert!(result.is_ok()); // Should still succeed but report MISSING for task
    }
}

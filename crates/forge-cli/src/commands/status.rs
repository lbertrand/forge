use anyhow::Result;
use forge_core::registry;
use std::path::PathBuf;

pub fn run(cwd: PathBuf) -> Result<()> {
    let manifest_path = cwd.join("forge/registry/manifest.json");
    let manifest = registry::read_manifest(&manifest_path)?;

    println!("Forge Status Report");
    println!("===================");
    println!("Project: {}", manifest.project);
    println!("Phase:   {}", manifest.compute_status(&cwd)?);
    println!();
    println!("Facility Configuration:");
    if manifest.config.gates.is_empty() {
        println!("- No quality gates configured.");
    } else {
        for (gate, command) in &manifest.config.gates {
            println!("- [Gate] {}: {}", gate, command);
        }
    }
    println!();
    println!("Registry State:");
    for spec in manifest.specifications {
        let spec_status = spec.compute_status(&cwd)?;
        println!(
            "- [S{:0>4}] {}: {}",
            spec.id.replace("S", ""),
            spec.title,
            spec_status
        );
        if let Some(blueprint_id) = &spec.blueprint {
            let blueprint_path = cwd.join(format!(
                "forge/registry/blueprints/{}/manifest.json",
                blueprint_id
            ));
            if let Ok(blueprint) = registry::read_blueprint(&blueprint_path) {
                let blueprint_status = blueprint.compute_status(&blueprint_path)?;
                println!("  └─ Blueprint: {} ({})", blueprint.title, blueprint_status);
                for task_id in blueprint.tasks {
                    let task_path = cwd.join(format!(
                        "forge/registry/blueprints/{}/tasks/{}.json",
                        blueprint_id, task_id
                    ));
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
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_run_status_success() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();

        let manifest_dir = path.join("forge/registry");
        fs::create_dir_all(&manifest_dir).unwrap();
        let manifest_content = r#"{
            "project": "Forge",
            "version": "0.1.0",
            "specifications": [
                {
                    "id": "S0001",
                    "title": "Infrastructure",
                    "file": "forge/specifications/S0001.md",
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
            "specification": "S0001"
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
            "specifications": [
                {
                    "id": "S0001",
                    "title": "Infrastructure",
                    "file": "forge/specifications/S0001.md",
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
            "specifications": [
                {
                    "id": "S0001",
                    "title": "Infrastructure",
                    "file": "forge/specifications/S0001.md",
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
            "specification": "S0001"
        }"#;
        fs::write(blueprint_dir.join("manifest.json"), blueprint_content).unwrap();

        // Create an invalid task file to trigger MISSING report
        fs::write(blueprint_dir.join("tasks/B0001-T01.json"), "invalid json").unwrap();

        let result = run(path);
        assert!(result.is_ok()); // Should still succeed but report MISSING for task
    }

    #[test]
    fn test_run_status_with_gates() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let manifest_dir = path.join("forge/registry");
        fs::create_dir_all(&manifest_dir).unwrap();

        let manifest_content = r#"{
            "project": "TestProject",
            "version": "0.1.0",
            "config": {
                "gates": {
                    "TestGate": "echo 1"
                }
            },
            "specifications": []
        }"#;
        fs::write(manifest_dir.join("manifest.json"), manifest_content).unwrap();

        let result = run(path);
        assert!(result.is_ok());
    }
}

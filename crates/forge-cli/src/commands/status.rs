use anyhow::Result;
use forge_core::registry::{self, TaskStatus};
use std::path::PathBuf;

pub fn run(cwd: PathBuf) -> Result<()> {
    let manifest_path = cwd.join("forge/registry/manifest.json");
    let manifest = registry::read_manifest(&manifest_path)?;

    println!("\x1b[1mForge Status Report\x1b[0m");
    println!("===================");
    println!("Project: \x1b[36m{}\x1b[0m", manifest.project);
    println!("Phase:   \x1b[35m{}\x1b[0m", manifest.compute_status(&cwd)?);
    println!();
    println!("\x1b[1mFacility Configuration:\x1b[0m");
    if manifest.config.gates.is_empty() {
        println!("- No quality gates configured.");
    } else {
        for (gate, command) in &manifest.config.gates {
            println!("- [Gate] {}: {}", gate, command);
        }
    }
    println!();

    println!("\x1b[1mRegistry State:\x1b[0m");
    let mut specs = manifest.specifications.clone();
    if let Some(schedule) = &manifest.production_schedule {
        specs.sort_by(|a, b| {
            let pos_a = schedule.iter().position(|s| s == &a.id).unwrap_or(usize::MAX);
            let pos_b = schedule.iter().position(|s| s == &b.id).unwrap_or(usize::MAX);

            if pos_a != pos_b {
                pos_a.cmp(&pos_b)
            } else {
                a.id.cmp(&b.id)
            }
        });
    }

    for spec in specs {
        let spec_status = spec.compute_status(&cwd)?;
        println!(
            "- [S{:0>4}] \x1b[1m{}\x1b[0m: {}",
            spec.id.replace("S", ""),
            spec.title,
            format_status(&spec_status.to_string())
        );
        if let Some(blueprint_id) = &spec.blueprint {
            let blueprint_path = cwd.join(format!(
                "forge/registry/blueprints/{}/manifest.json",
                blueprint_id
            ));
            if let Ok(blueprint) = registry::read_blueprint(&blueprint_path) {
                let blueprint_status = blueprint.compute_status(&blueprint_path)?;

                let mut completed_count = 0;
                let mut active_tasks = Vec::new();

                for task_id in blueprint.tasks {
                    let task_path = cwd.join(format!(
                        "forge/registry/blueprints/{}/tasks/{}.json",
                        blueprint_id, task_id
                    ));
                    if let Ok(task) = registry::read_task(&task_path) {
                        if task.status == TaskStatus::Completed {
                            completed_count += 1;
                        } else {
                            active_tasks.push(task);
                        }
                    }
                }

                print!(
                    "  └─ Blueprint: {} ({})",
                    blueprint.title,
                    format_status(&blueprint_status.to_string())
                );
                if completed_count > 0 && active_tasks.is_empty() {
                    println!(" -> \x1b[32m{} tasks completed\x1b[0m", completed_count);
                } else if completed_count > 0 {
                    println!(" (\x1b[32m{} completed\x1b[0m)", completed_count);
                } else {
                    println!();
                }

                for task in active_tasks {
                    println!(
                        "     ├─ [Task] {}: {}",
                        task.id,
                        format_status(&task.status.to_string())
                    );
                }
            } else {
                println!("  └─ Blueprint: {} (\x1b[31mMISSING\x1b[0m)", blueprint_id);
            }
        }
    }

    Ok(())
}

fn format_status(status: &str) -> String {
    match status {
        "COMPLETED" | "VERIFIED" => format!("\x1b[32m{}\x1b[0m", status),
        "IN_PROGRESS" | "IMPLEMENTATION" => format!("\x1b[33m{}\x1b[0m", status),
        "REVIEW" => format!("\x1b[35m{}\x1b[0m", status),
        "READY" | "APPROVED" => format!("\x1b[36m{}\x1b[0m", status),
        "DEPRECATED" => format!("\x1b[2m{}\x1b[0m", status), // Dimmed for Deprecated
        "STUCK" | "DEAD-LETTER" | "MISSING" => format!("\x1b[31;1m{}\x1b[0m", status),
        _ => status.to_string(),
    }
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

    #[test]
    fn test_run_status_task_malformed() {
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
        fs::write(blueprint_dir.join("tasks/malformed.json"), "{ invalid json").unwrap();

        let result = run(path);
        assert!(result.is_ok()); // Should still succeed but skip the malformed task
    }

    #[test]
    fn test_run_status_task_missing() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let manifest_dir = path.join("forge/registry");
        fs::create_dir_all(&manifest_dir).unwrap();
        let manifest_content = r#"{
            "project":"T",
            "version":"1",
            "specifications":[{"id":"S1","title":"S1","file":"S1.md","blueprint":"B1"}]
        }"#;
        fs::write(manifest_dir.join("manifest.json"), manifest_content).unwrap();

        let blueprint_dir = path.join("forge/registry/blueprints/B1");
        fs::create_dir_all(blueprint_dir.join("tasks")).unwrap();
        let blueprint_content = r#"{"id":"B1","title":"T","specification":"S1"}"#;
        fs::write(blueprint_dir.join("manifest.json"), blueprint_content).unwrap();

        // Create invalid task file (invalid JSON)
        fs::write(blueprint_dir.join("tasks/T1.json"), "invalid").unwrap();

        let result = run(path);
        // It succeeds because the loop in run() ignores the Err from read_task
        assert!(result.is_ok());
    }

    #[test]
    fn test_run_status_with_active_tasks() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();

        let manifest_dir = path.join("forge/registry");
        fs::create_dir_all(&manifest_dir).unwrap();
        let manifest_json = serde_json::json!({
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
        });
        fs::write(
            manifest_dir.join("manifest.json"),
            manifest_json.to_string(),
        )
        .unwrap();

        let blueprint_dir = path.join("forge/registry/blueprints/B0001");
        fs::create_dir_all(blueprint_dir.join("tasks")).unwrap();
        let blueprint_content = r#"{
            "id": "B0001",
            "title": "Infrastructure Blueprint",
            "specification": "S0001",
            "tasks": ["T1", "T2"]
        }"#;
        fs::write(blueprint_dir.join("manifest.json"), blueprint_content).unwrap();

        // One completed, one active
        let t1 = r#"{"id":"T1","blueprint":"B0001","title":"T1","status":"COMPLETED","depends_on":[],"blocks":[],"ears_requirements":[]}"#;
        let t2 = r#"{"id":"T2","blueprint":"B0001","title":"T2","status":"IN_PROGRESS","depends_on":[],"blocks":[],"ears_requirements":[]}"#;
        fs::write(blueprint_dir.join("tasks/T1.json"), t1).unwrap();
        fs::write(blueprint_dir.join("tasks/T2.json"), t2).unwrap();

        let result = run(path);
        assert!(result.is_ok());
    }
}

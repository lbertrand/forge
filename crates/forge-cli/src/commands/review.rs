use anyhow::{Result, anyhow};
use forge_core::registry::read_manifest;
use forge_core::traceability::TraceabilityProvider;
use std::path::PathBuf;
use std::process::Command;

pub fn run(cwd: PathBuf) -> Result<()> {
    println!("Quality Gate Initiated (Chief active)");

    let manifest_path = cwd.join("forge/registry/manifest.json");
    if !manifest_path.exists() {
        return Err(anyhow!("Manifest not found at {:?}", manifest_path));
    }

    let manifest = read_manifest(&manifest_path)?;
    println!("Executing Quality Gates for project: {}", manifest.project);

    // 1. Traceability Check
    println!("--- Traceability & Spec Compliance Report ---");
    let provider = TraceabilityProvider::new(&cwd);

    // Get latest commit message
    let output = Command::new("git")
        .arg("-C")
        .arg(&cwd)
        .args(["log", "-1", "--pretty=%B"])
        .output()?;

    let commit_msg = String::from_utf8_lossy(&output.stdout);
    match provider.trace_commit(&commit_msg) {
        Ok(reqs) => {
            println!("Commit traced to Task ID in message.");
            println!("Associated EARS Requirements:");
            for req in reqs {
                println!("  [✓] {}", req);
            }

            // Identify Blueprint and Check BDD/Design Compliance
            if let Some(task_id) = forge_core::traceability::extract_task_id(&commit_msg)
                && let Ok(task) = provider.get_task(&task_id)
            {
                let blueprint_id = task.blueprint;
                let blueprint_path = cwd.join(format!(
                    "forge/registry/blueprints/{}/blueprint.md",
                    blueprint_id
                ));

                if blueprint_path.exists() {
                    print!("Checking BDD Scenarios (RE-31)... ");
                    match forge_core::validator::SpecificationValidator::check_bdd_scenarios(
                        &blueprint_path,
                        &cwd,
                    ) {
                        Ok(_) => println!("\x1b[32mPASSED\x1b[0m"),
                        Err(e) => {
                            println!("\x1b[31mFAILED\x1b[0m");
                            return Err(anyhow!("BDD Scenario check failed: {}", e));
                        }
                    }

                    print!("Checking Technical Design (RE-33)... ");
                    let content = std::fs::read_to_string(&blueprint_path)?;
                    if content.contains("TECHNICAL DESIGN") {
                        println!("\x1b[32mPASSED\x1b[0m");
                    } else {
                        println!("\x1b[31mFAILED\x1b[0m");
                        return Err(anyhow!(
                            "Mandatory TECHNICAL DESIGN section missing in blueprint {}",
                            blueprint_id
                        ));
                    }
                }
            }
        }
        Err(e) => {
            println!("Warning: Traceability check incomplete: {}", e);
        }
    }
    println!("---------------------------------------------");

    // 2. Execute Quality Gates
    for (name, command) in &manifest.config.gates {
        println!("Running Gate [{}]: {}", name, command);

        let status = Command::new("sh")
            .arg("-c")
            .arg(command)
            .current_dir(&cwd)
            .status()?;

        if !status.success() {
            return Err(anyhow!(
                "Quality Gate [{}] failed with status: {}",
                name,
                status
            ));
        }
        println!("Gate [{}] PASSED", name);
    }

    // 3. Modularity Compliance Check (RE-33, RE-36)
    println!("Running Modularity Compliance Check (SCALPEL)...");
    let mut files_checked = 0;
    // We pragmatically scan crates/ for modularity violations
    let crates_dir = cwd.join("crates");
    if crates_dir.exists() {
        for entry in walkdir::WalkDir::new(&crates_dir)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let path = entry.path();
            if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("rs") {
                forge_core::validator::ModularityValidator::check_file_health(path)?;
                files_checked += 1;
            }
        }
    }
    println!("Modularity verified across {} files.", files_checked);

    println!("All Quality Gates PASSED. Task is ready for Director review.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::process::Command;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_review_success() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        // 1. Setup Manifest
        let reg_dir = path.join("forge/registry");
        std::fs::create_dir_all(&reg_dir).unwrap();
        let manifest = r#"{
            "project": "Test",
            "version": "0.1.0",
            "config": {
                "gates": {
                    "test": "echo PASS"
                }
            },
            "specifications": [],
            "proposals": []
        }"#;
        std::fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        // 2. Setup Git
        Command::new("git").arg("init").arg(path).output().unwrap();
        Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["config", "user.email", "test@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["config", "user.name", "test"])
            .output()
            .unwrap();
        std::fs::write(path.join("file.txt"), "content").unwrap();
        Command::new("git")
            .arg("-C")
            .arg(path)
            .arg("add")
            .arg(".")
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg("commit")
            .arg("-m")
            .arg("feat(B0001-T01): commit")
            .output()
            .unwrap();

        // 3. Setup crates directory for modularity check
        let crates_dir = path.join("crates");
        fs::create_dir_all(&crates_dir).unwrap();
        fs::write(crates_dir.join("lib.rs"), "pub fn test() {}").unwrap();

        let result = run(path.to_path_buf());
        assert!(result.is_ok());
    }
    #[tokio::test]
    async fn test_review_gate_failure() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        // 1. Setup Manifest with FAILING gate
        let reg_dir = path.join("forge/registry");
        std::fs::create_dir_all(&reg_dir).unwrap();
        let manifest = r#"{
            "project": "Fail",
            "version": "0.1.0",
            "config": {
                "gates": {
                    "fail": "exit 1"
                }
            },
            "specifications": [],
            "proposals": []
        }"#;
        std::fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        let result = run(path.to_path_buf());
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Quality Gate [fail] failed")
        );
    }

    #[test]
    fn test_review_missing_manifest() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let result = run(path);
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Manifest not found")
        );
    }

    #[test]
    fn test_review_with_traceability() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        // Init git repo
        let repo = git2::Repository::init(path).unwrap();
        let mut config = repo.config().unwrap();
        config.set_str("user.name", "Test").unwrap();
        config.set_str("user.email", "test@example.com").unwrap();

        // Create manifest
        let reg_dir = path.join("forge/registry");
        std::fs::create_dir_all(&reg_dir).unwrap();
        let manifest = r#"{
            "project": "Test",
            "version": "0.1.0",
            "config": {"gates": {}},
            "specifications": [
                {
                    "id": "S0001",
                    "title": "Spec 1",
                    "file": "S0001.md",
                    "blueprint": "B0001"
                }
            ],
            "proposals": []
        }"#;
        std::fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        // Create blueprint with a task
        let b_dir = reg_dir.join("blueprints/B0001");
        std::fs::create_dir_all(b_dir.join("tasks")).unwrap();
        let b_manifest = r#"{"id": "B0001", "title": "B1", "specification": "S0001"}"#;
        std::fs::write(b_dir.join("manifest.json"), b_manifest).unwrap();

        let task = forge_core::registry::Task {
            id: "B0001-T01".to_string(),
            blueprint: "B0001".to_string(),
            title: "T1".to_string(),
            status: forge_core::registry::TaskStatus::Completed,
            ears_requirements: vec!["REQ-1".to_string()],
            ..Default::default()
        };
        std::fs::write(
            b_dir.join("tasks/B0001-T01.json"),
            serde_json::to_string(&task).unwrap(),
        )
        .unwrap();

        // Verify traceability provider can find it
        let provider = forge_core::traceability::TraceabilityProvider::new(path);
        let reqs = provider
            .get_requirements("B0001-T01")
            .expect("Should find requirements");
        assert_eq!(reqs.len(), 1);

        // Commit with task ID
        std::fs::write(path.join("dummy.txt"), "data").unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("dummy.txt")).unwrap();
        let tree_id = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_id).unwrap();
        let sig = repo.signature().unwrap();
        repo.commit(Some("HEAD"), &sig, &sig, "B0001-T01", &tree, &[])
            .unwrap();

        // Add compliance section to blueprint to pass checks
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::write(
            b_dir.join("blueprint.md"),
            "# B1\n## 2. TECHNICAL DESIGN\n## 3. BDD SCENARIOS\n* GIVEN a WHEN b THEN c\n",
        )
        .unwrap();

        let result = run(path.to_path_buf());
        assert!(result.is_ok());
    }

    #[test]
    fn test_review_blueprint_compliance_bdd_fail() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        // 1. Setup Manifest
        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();

        let manifest = r#"{
            "project": "Test",
            "version": "0.1.0",
            "config": {"gates": {}},
            "specifications": [
                {"id": "S0001", "title": "S1", "file": "S1.md", "blueprint": "B0001"}
            ],
            "proposals": []
        }"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        // 2. Setup Blueprint (HAS DESIGN but INVALID BDD in Section 3.1)
        fs::write(
            b_dir.join("blueprint.md"),
            "# B1\n## 2. TECHNICAL DESIGN\n## 3. BDD SCENARIOS\n### 3.1 Edge Case Catalog\n* GIVEN a state without the required keywords\n",
        )
        .unwrap();

        // 3. Setup Task
        let task = forge_core::registry::Task {
            id: "B0001-T01".to_string(),
            blueprint: "B0001".to_string(),
            ..Default::default()
        };
        fs::write(
            b_dir.join("tasks/B0001-T01.json"),
            serde_json::to_string(&task).unwrap(),
        )
        .unwrap();

        // 4. Setup Git
        let repo = git2::Repository::init(path).unwrap();
        let sig = repo.signature().unwrap();
        fs::write(path.join("file"), "x").unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("file")).unwrap();
        let tree_id = index.write_tree().unwrap();
        repo.commit(
            Some("HEAD"),
            &sig,
            &sig,
            "feat(B0001-T01): commit",
            &repo.find_tree(tree_id).unwrap(),
            &[],
        )
        .unwrap();

        let result = run(path.to_path_buf());
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("BDD Scenario check failed")
        );
    }

    #[test]
    fn test_review_blueprint_compliance_design_fail() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        // 1. Setup Manifest
        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();

        let manifest = r#"{
            "project": "Test",
            "version": "0.1.0",
            "config": {"gates": {}},
            "specifications": [
                {"id": "S0001", "title": "S1", "file": "S1.md", "blueprint": "B0001"}
            ],
            "proposals": []
        }"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        // 2. Setup Blueprint (WITH BDD, LACKS DESIGN SECTION)
        fs::write(
            b_dir.join("blueprint.md"),
            "# B1\n## 3. BDD SCENARIOS\n* GIVEN a WHEN b THEN c\n",
        )
        .unwrap();

        // 3. Setup Task
        let task = forge_core::registry::Task {
            id: "B0001-T01".to_string(),
            blueprint: "B0001".to_string(),
            ..Default::default()
        };
        fs::write(
            b_dir.join("tasks/B0001-T01.json"),
            serde_json::to_string(&task).unwrap(),
        )
        .unwrap();

        // 4. Setup Git
        let repo = git2::Repository::init(path).unwrap();
        let sig = repo.signature().unwrap();
        fs::write(path.join("file"), "x").unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("file")).unwrap();
        let tree_id = index.write_tree().unwrap();
        repo.commit(
            Some("HEAD"),
            &sig,
            &sig,
            "feat(B0001-T01): commit",
            &repo.find_tree(tree_id).unwrap(),
            &[],
        )
        .unwrap();

        let result = run(path.to_path_buf());
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Mandatory TECHNICAL DESIGN section missing")
        );
    }
}

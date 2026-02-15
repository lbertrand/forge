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
    println!("--- Traceability Report ---");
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
        }
        Err(e) => {
            println!("Warning: Traceability check incomplete: {}", e);
        }
    }
    println!("---------------------------");

    // 2. Execute Quality Gates
    for (name, command) in &manifest.config.gates {
        println!("Running Gate [{}]: {}", name, command);

        let status = if cfg!(target_os = "windows") {
            Command::new("cmd")
                .arg("/C")
                .arg(command)
                .current_dir(&cwd)
                .status()?
        } else {
            Command::new("sh")
                .arg("-c")
                .arg(command)
                .current_dir(&cwd)
                .status()?
        };

        if !status.success() {
            return Err(anyhow!(
                "Quality Gate [{}] failed with status: {}",
                name,
                status
            ));
        }
        println!("Gate [{}] PASSED", name);
    }

    println!("All Quality Gates PASSED. Task is ready for Director review.");
    Ok(())
}

#[cfg(test)]
mod additional_review_tests {
    use super::*;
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
            "specifications": []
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
            .arg(path)
            .args(["commit", "-m", "feat(B0001-T01): commit"])
            .output()
            .unwrap();

        let result = run(path.to_path_buf());
        assert!(result.is_ok());
    }
}

#[cfg(test)]
mod review_failure_tests {
    use super::*;
    use tempfile::tempdir;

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
            "specifications": []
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
}

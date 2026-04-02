use anyhow::{Result, anyhow};
use console::style;
use dialoguer::{Sort, theme::ColorfulTheme};
use forge_core::pure::task_machine::BlueprintStatus;
use forge_core::registry;
use forge_core::workspace::WorkspaceManager;
use std::path::{Path, PathBuf};

pub async fn run(cwd: PathBuf) -> Result<()> {
    let workspace = WorkspaceManager::new(&cwd);

    // 0. Ensure the workspace is clean before starting
    if let Err(e) = check_workspace_sanitary(&workspace) {
        anyhow::bail!("{} {}", style("⚠").red(), e);
    }

    let manifest_json = cwd.join("forge/registry/manifest.json");
    let manifest_toon = cwd.join("forge/registry/manifest.toon");

    let manifest_path = if manifest_toon.exists() {
        manifest_toon
    } else if manifest_json.exists() {
        manifest_json
    } else {
        return Err(anyhow!(
            "Manifest not found in forge/registry/. Run 'forge init' first."
        ));
    };

    let mut manifest = registry::read_manifest(&manifest_path)?;

    // 1. Get eligible specifications
    let eligible_specs = get_eligible_specs(&cwd, &manifest)?;

    if eligible_specs.is_empty() {
        println!("{}", style("No eligible specifications (APPROVED or IMPLEMENTATION with a blueprint) found to prioritize.").yellow());
        return Ok(());
    }

    let items: Vec<String> = eligible_specs
        .iter()
        .map(|s| format!("[{}] {}", s.id, s.title))
        .collect();

    println!("{}", style("Forge Production Scheduler").bold().cyan());
    println!(
        "{}",
        style("Reorder specifications to define the production schedule.").dim()
    );
    println!(
        "{}",
        style("Use Up/Down to navigate, Space to pick up/drop, and Enter to confirm.").dim()
    );
    println!();

    // 2. Interactive Reordering (Sort)
    let sorted_indices = Sort::with_theme(&ColorfulTheme::default())
        .with_prompt("Order specifications (top is highest priority)")
        .items(&items)
        .report(false)
        .interact_opt()?;

    let sorted_indices = match sorted_indices {
        Some(indices) => indices,
        None => {
            println!(
                "{}",
                style("Prioritization cancelled. No changes made.").yellow()
            );
            return Ok(());
        }
    };

    // 3. Apply the new order
    apply_prioritization(
        &manifest_path,
        &mut manifest,
        &eligible_specs,
        &sorted_indices,
        &workspace,
    )?;

    Ok(())
}

pub fn apply_prioritization(
    manifest_path: &Path,
    manifest: &mut registry::Manifest,
    eligible_specs: &[registry::SpecificationEntry],
    sorted_indices: &[usize],
    workspace: &WorkspaceManager,
) -> Result<()> {
    // 3. Update the manifest based on the new order
    let new_schedule = update_schedule_from_indices(eligible_specs, sorted_indices);
    println!();
    println!("{}", style("Updated Production Schedule:").bold().yellow());
    for (i, spec_id) in new_schedule.iter().enumerate() {
        let empty = "".to_string();
        let spec_title = eligible_specs
            .iter()
            .find(|s| &s.id == spec_id)
            .map(|s| &s.title)
            .unwrap_or(&empty);
        println!(
            "  {}. [{}] {}",
            i + 1,
            style(spec_id).bold(),
            style(spec_title).dim()
        );
    }

    manifest.production_schedule = Some(new_schedule);
    registry::write_manifest(manifest_path, manifest)?;

    println!();
    println!(
        "{}",
        style("✔ Production schedule saved successfully.")
            .green()
            .bold()
    );

    // 4. Automatic commit
    if let Err(e) = workspace.commit_file(manifest_path, "chore: update production schedule") {
        println!(
            "  {} Failed to auto-commit manifest changes: {}",
            style("⚠").red(),
            e
        );
    } else {
        println!(
            "  {} Priority changes committed to history.",
            style("✓").green().dim()
        );
    }

    Ok(())
}

fn check_workspace_sanitary(workspace: &WorkspaceManager) -> Result<()> {
    if workspace.is_inside_work_tree() && !workspace.is_sanitary()? {
        return Err(anyhow!(
            "Workspace is not clean. Please commit or stash changes before managing priority."
        ));
    }
    Ok(())
}

pub fn update_schedule_from_indices(
    eligible_specs: &[registry::SpecificationEntry],
    indices: &[usize],
) -> Vec<String> {
    let mut new_schedule = Vec::new();
    for &idx in indices {
        if idx < eligible_specs.len() {
            new_schedule.push(eligible_specs[idx].id.clone());
        }
    }
    new_schedule
}

fn get_eligible_specs(
    cwd: &Path,
    manifest: &registry::Manifest,
) -> Result<Vec<registry::SpecificationEntry>> {
    let mut eligible_specs = Vec::new();
    for spec in &manifest.specifications {
        if spec.id == "S0000" || spec.blueprint.is_none() {
            continue;
        }
        let status = spec.compute_status(cwd)?;
        if status == BlueprintStatus::Approved
            || status == BlueprintStatus::Proposed
            || status == BlueprintStatus::Implementation
        {
            eligible_specs.push(spec.clone());
        }
    }

    // Sort focus by current schedule position
    let current_schedule = manifest.production_schedule.clone().unwrap_or_default();
    eligible_specs.sort_by(|a, b| {
        let pos_a = current_schedule
            .iter()
            .position(|s| s == &a.id)
            .unwrap_or(usize::MAX);
        let pos_b = current_schedule
            .iter()
            .position(|s| s == &b.id)
            .unwrap_or(usize::MAX);
        pos_a.cmp(&pos_b)
    });

    Ok(eligible_specs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::registry::{Manifest, SpecificationEntry};
    use std::fs;
    use std::process::Command;
    use tempfile::tempdir;

    #[test]
    fn test_get_eligible_specs() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        let manifest = Manifest {
            production_schedule: Some(vec!["S2".to_string(), "S1".to_string()]),
            specifications: vec![
                SpecificationEntry {
                    id: "S1".to_string(),
                    file: "S1.md".to_string(),
                    blueprint: Some("B1".to_string()),
                    status: Some(BlueprintStatus::Approved),
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S2".to_string(),
                    file: "S2.md".to_string(),
                    blueprint: Some("B2".to_string()),
                    status: Some(BlueprintStatus::Approved),
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S0000".to_string(),
                    file: "S0.md".to_string(),
                    blueprint: None,
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S4".to_string(),
                    file: "S4.md".to_string(),
                    blueprint: None,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        fs::write(path.join("S1.md"), "# S1\nStatus: APPROVED").unwrap();
        fs::write(path.join("S2.md"), "# S2\nStatus: APPROVED").unwrap();

        let eligible = get_eligible_specs(path, &manifest).unwrap();

        // Should only have S1 and S2, ordered by schedule (S2 then S1)
        assert_eq!(eligible.len(), 2);
        assert_eq!(eligible[0].id, "S2");
        assert_eq!(eligible[1].id, "S1");
    }

    #[test]
    fn test_get_eligible_specs_status_fail() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let manifest = Manifest {
            specifications: vec![SpecificationEntry {
                id: "S1".to_string(),
                file: "missing.md".to_string(),
                blueprint: Some("B1".to_string()),
                ..Default::default()
            }],
            ..Default::default()
        };
        let res = get_eligible_specs(path, &manifest);
        assert!(res.is_err());
    }

    #[test]
    fn test_get_eligible_specs_filtering() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        let manifest = Manifest {
            specifications: vec![
                SpecificationEntry {
                    id: "S1".to_string(),
                    file: "S1.md".to_string(),
                    blueprint: Some("B1".to_string()),
                    status: Some(BlueprintStatus::Verified),
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S2".to_string(),
                    file: "S2.md".to_string(),
                    blueprint: Some("B2".to_string()),
                    status: Some(BlueprintStatus::Proposed),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        fs::write(path.join("S1.md"), "# S1\nStatus: VERIFIED").unwrap();
        fs::write(path.join("S2.md"), "# S2\nStatus: PROPOSED").unwrap();

        let eligible = get_eligible_specs(path, &manifest).unwrap();
        // VERIFIED should be filtered out, PROPOSED should be included
        assert_eq!(eligible.len(), 1);
        assert_eq!(eligible[0].id, "S2");
    }

    #[test]
    fn test_update_schedule_from_indices() {
        let specs = vec![
            registry::SpecificationEntry {
                id: "S1".to_string(),
                ..Default::default()
            },
            registry::SpecificationEntry {
                id: "S2".to_string(),
                ..Default::default()
            },
        ];
        let indices = vec![1, 0];
        let schedule = update_schedule_from_indices(&specs, &indices);
        assert_eq!(schedule, vec!["S2".to_string(), "S1".to_string()]);

        // Out of bounds
        let schedule = update_schedule_from_indices(&specs, &[2, 0]);
        assert_eq!(schedule, vec!["S1".to_string()]);
    }

    #[test]
    fn test_check_workspace_sanitary() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let ws = WorkspaceManager::new(path);

        // Not inside a work tree
        assert!(check_workspace_sanitary(&ws).is_ok());

        // Inside a clean work tree
        Command::new("git")
            .arg("init")
            .current_dir(path)
            .output()
            .unwrap();
        Command::new("git")
            .args(["config", "user.email", "test@example.com"])
            .current_dir(path)
            .output()
            .unwrap();
        Command::new("git")
            .args(["config", "user.name", "test"])
            .current_dir(path)
            .output()
            .unwrap();
        fs::write(path.join("README.md"), "test").unwrap();
        Command::new("git")
            .arg("add")
            .arg(".")
            .current_dir(path)
            .output()
            .unwrap();
        Command::new("git")
            .args(["commit", "-m", "init"])
            .current_dir(path)
            .output()
            .unwrap();

        assert!(check_workspace_sanitary(&ws).is_ok());

        // Dirty work tree
        fs::write(path.join("dirty.txt"), "dirty").unwrap();
        assert!(check_workspace_sanitary(&ws).is_err());
    }

    #[tokio::test]
    async fn test_update_schedule_with_invalid_indices() {
        let specs = vec![
            SpecificationEntry {
                id: "S1".to_string(),
                ..Default::default()
            },
            SpecificationEntry {
                id: "S2".to_string(),
                ..Default::default()
            },
        ];
        // Reorder and include invalid
        let schedule = update_schedule_from_indices(&specs, &[1, 0, 5]);
        assert_eq!(schedule, vec!["S2", "S1"]);
    }

    #[tokio::test]
    async fn test_get_eligible_specs_excludes_blueprintless() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let manifest = Manifest {
            specifications: vec![SpecificationEntry {
                id: "S1".to_string(),
                blueprint: None,
                ..Default::default()
            }],
            ..Default::default()
        };
        // Correct order: path, manifest
        let eligible = get_eligible_specs(&path, &manifest).unwrap();
        assert!(eligible.is_empty());
    }

    #[tokio::test]
    async fn test_priority_run_interactive_reorder() {
        let _guard = forge_core::test_utils::SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();

        let manifest = Manifest {
            project: "Test".to_string(),
            version: "1".to_string(),
            specifications: vec![
                SpecificationEntry {
                    id: "S1".to_string(),
                    title: "S1".to_string(),
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S2".to_string(),
                    title: "S2".to_string(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        registry::write_manifest(&reg_dir.join("manifest.json"), &manifest).unwrap();

        // Create blueprint manifests so specs are eligible
        for id in ["B1", "B2"] {
            let b_dir = reg_dir.join(format!("blueprints/{}", id));
            fs::create_dir_all(&b_dir).unwrap();
            let b_manifest = registry::Blueprint {
                id: id.to_string(),
                title: id.to_string(),
                status: Some(registry::BlueprintStatus::Implementation),
                ..Default::default()
            };
            fs::write(
                b_dir.join("manifest.json"),
                serde_json::to_string(&b_manifest).unwrap(),
            )
            .unwrap();
        }

        // Mock stdin: "1,0\n" (reorder) then "y\n" (confirm)
        // But run() uses std::io::stdin() which we can't easily mock here.
        // However, we can test the internal functions.
    }

    #[tokio::test]
    async fn test_priority_run_no_eligible() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();
        let manifest = registry::Manifest {
            project: "Test".to_string(),
            version: "1".to_string(),
            specifications: vec![],
            ..Default::default()
        };
        registry::write_manifest(&reg_dir.join("manifest.json"), &manifest).unwrap();

        let res = run(path).await;
        assert!(res.is_ok());
    }

    #[tokio::test]
    async fn test_apply_prioritization_with_git() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        // Init git repo
        Command::new("git")
            .arg("init")
            .current_dir(path)
            .output()
            .unwrap();
        Command::new("git")
            .args(["config", "user.email", "test@example.com"])
            .current_dir(path)
            .output()
            .unwrap();
        Command::new("git")
            .args(["config", "user.name", "test"])
            .current_dir(path)
            .output()
            .unwrap();

        let manifest_path = path.join("forge/registry/manifest.json");
        fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();

        let mut manifest = Manifest {
            specifications: vec![SpecificationEntry {
                id: "S1".to_string(),
                title: "Spec 1".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };

        // Create initial manifest and commit it
        registry::write_manifest(&manifest_path, &manifest).unwrap();
        Command::new("git")
            .arg("add")
            .arg(".")
            .current_dir(path)
            .output()
            .unwrap();
        Command::new("git")
            .args(["commit", "-m", "initial manifest"])
            .current_dir(path)
            .output()
            .unwrap();

        let eligible_specs = manifest.specifications.clone();
        let sorted_indices = vec![0];
        let ws = WorkspaceManager::new(path);

        apply_prioritization(
            &manifest_path,
            &mut manifest,
            &eligible_specs,
            &sorted_indices,
            &ws,
        )
        .unwrap();

        assert_eq!(
            manifest.production_schedule.unwrap(),
            vec!["S1".to_string()]
        );

        // Verify it was committed
        let log = Command::new("git")
            .arg("log")
            .arg("--oneline")
            .current_dir(path)
            .output()
            .unwrap();
        let log_str = String::from_utf8_lossy(&log.stdout);
        assert!(log_str.contains("chore: update production schedule"));
    }

    #[tokio::test]
    async fn test_priority_run_aborts_on_dirty_worktree() {
        let _guard = forge_core::test_utils::SERIAL_TEST.lock().await.unwrap();
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // Setup git repo but with uncommitted changes
        let _repo = git2::Repository::init(&path).unwrap();
        std::fs::write(path.join("dirty.txt"), "dirty").unwrap();

        let res = run(path).await;
        assert!(res.is_err());
        assert!(res.unwrap_err().to_string().contains("⚠"));
    }
}

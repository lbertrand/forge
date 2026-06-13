use anyhow::{Result, anyhow};
use console::style;
use dialoguer::{Sort, theme::ColorfulTheme};
use forge_core::pure::task_machine::SpecificationStatus;
use forge_core::registry;
use forge_core::workspace::WorkspaceManager;
use std::path::{Path, PathBuf};

pub async fn run(cwd: PathBuf) -> Result<()> {
    let workspace = WorkspaceManager::new(&cwd);

    // 0. Ensure the workspace is clean before starting
    if let Err(e) = check_workspace_sanitary(&workspace) {
        anyhow::bail!("{} {}", style("⚠").red(), e);
    }

    let root = forge_core::workspace_manager::WorkspaceManager::find_forge_root_from(&cwd)
        .unwrap_or_else(|| cwd.clone());
    let manifest_path = root.join("forge/registry/manifest.json");

    if !manifest_path.exists() {
        return Err(anyhow!(
            "Manifest not found in forge/registry/. Run 'forge init' first."
        ));
    }

    let manifest = registry::read_manifest(&manifest_path, None)?;

    // 1. Get eligible specifications
    let eligible_specs = get_eligible_specs(&manifest);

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
    apply_prioritization(&manifest_path, &eligible_specs, &sorted_indices, &workspace)?;

    Ok(())
}

pub fn apply_prioritization(
    manifest_path: &Path,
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

    let patch = serde_json::json!({
        "production_schedule": new_schedule
    });
    registry::patch_manifest(manifest_path, patch, None)?;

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

pub fn get_eligible_specs(manifest: &registry::Manifest) -> Vec<registry::SpecificationEntry> {
    let mut eligible_specs = Vec::new();
    for spec in &manifest.specifications {
        if spec.blueprints.is_empty() {
            continue;
        }
        let status = spec.compute_status();
        if status == SpecificationStatus::Approved || status == SpecificationStatus::Implementation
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

    eligible_specs
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::pure::task_machine::TaskStatus;
    use forge_core::registry::{BlueprintEntry, Manifest, SpecificationEntry, manifest::TaskEntry};
    use forge_core::workspace::WorkspaceManager;
    use tempfile::tempdir;

    mod when_filtering_and_sorting_eligible_specifications {
        use super::*;

        #[test]
        fn should_filter_eligible_specifications_based_on_blueprints() {
            let mut manifest = Manifest::default();

            // Spec 1: Eligible (has tasks)
            let s1 = SpecificationEntry {
                id: "S1".to_string(),
                blueprints: vec![BlueprintEntry {
                    id: "B1".to_string(),
                    tasks: vec![TaskEntry {
                        id: "T1".to_string(),
                        computed_status: TaskStatus::Ready,
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            };

            // Spec 2: Empty - Not eligible
            let s2 = SpecificationEntry {
                id: "S2".to_string(),
                ..Default::default()
            };

            manifest.specifications = vec![s1, s2];

            let eligible = get_eligible_specs(&manifest);
            // S1 has blueprint, S2 doesn't.
            assert_eq!(eligible.len(), 1);
            assert_eq!(eligible[0].id, "S1");
        }

        #[test]
        fn should_sort_eligible_specifications_by_current_schedule_position() {
            let s1 = SpecificationEntry {
                id: "S1".to_string(),
                blueprints: vec![BlueprintEntry {
                    tasks: vec![TaskEntry {
                        id: "T1".to_string(),
                        computed_status: TaskStatus::InProgress,
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            };
            let s2 = SpecificationEntry {
                id: "S2".to_string(),
                blueprints: vec![BlueprintEntry {
                    tasks: vec![TaskEntry {
                        id: "T1".to_string(),
                        computed_status: TaskStatus::InProgress,
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            };
            let s3 = SpecificationEntry {
                id: "S3".to_string(),
                blueprints: vec![BlueprintEntry {
                    tasks: vec![TaskEntry {
                        id: "T1".to_string(),
                        computed_status: TaskStatus::InProgress,
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            };

            let manifest = Manifest {
                production_schedule: Some(vec!["S2".to_string(), "S1".to_string()]),
                specifications: vec![s1, s2, s3],
                ..Default::default()
            };

            let eligible = get_eligible_specs(&manifest);
            // Should be ordered by schedule: S2, S1, then others (S3)
            assert_eq!(eligible.len(), 3);
            assert_eq!(eligible[0].id, "S2");
            assert_eq!(eligible[1].id, "S1");
            assert_eq!(eligible[2].id, "S3");
        }

        #[test]
        fn should_update_schedule_from_provided_indices() {
            let s1 = SpecificationEntry {
                id: "S1".to_string(),
                ..Default::default()
            };
            let s2 = SpecificationEntry {
                id: "S2".to_string(),
                ..Default::default()
            };
            let eligible = vec![s1, s2];

            let indices = vec![1, 0];
            let schedule = update_schedule_from_indices(&eligible, &indices);
            assert_eq!(schedule, vec!["S2", "S1"]);

            // Out of bounds index
            let indices = vec![0, 99];
            let schedule = update_schedule_from_indices(&eligible, &indices);
            assert_eq!(schedule, vec!["S1"]);
        }
    }

    mod when_prioritizing_specifications {
        use super::*;

        #[test]
        fn should_successfully_apply_prioritization_and_update_manifest() {
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();
            let manifest_path = path.join("manifest.json");
            let workspace = WorkspaceManager::new(&path);

            let mut manifest = Manifest::default();
            let mut s1 = SpecificationEntry {
                id: "S1".to_string(),
                ..Default::default()
            };
            s1.blueprints.push(BlueprintEntry {
                id: "B1".to_string(),
                ..Default::default()
            });
            let mut s2 = SpecificationEntry {
                id: "S2".to_string(),
                ..Default::default()
            };
            s2.blueprints.push(BlueprintEntry {
                id: "B2".to_string(),
                ..Default::default()
            });
            manifest.specifications = vec![s1.clone(), s2.clone()];

            registry::write_manifest(&manifest_path, &manifest).unwrap();

            let indices = vec![1, 0]; // Swap order
            apply_prioritization(&manifest_path, &[s1, s2], &indices, &workspace).unwrap();

            let updated = registry::read_manifest(&manifest_path, None).unwrap();
            assert_eq!(updated.production_schedule.unwrap(), vec!["S2", "S1"]);
        }

        #[tokio::test]
        async fn should_fail_to_run_if_manifest_is_not_found() {
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();
            let res = run(path).await;
            assert!(res.is_err());
            assert!(res.unwrap_err().to_string().contains("Manifest not found"));
        }

        #[tokio::test]
        async fn should_succeed_with_no_eligible_specifications() {
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();
            let reg_dir = path.join("forge/registry");
            std::fs::create_dir_all(&reg_dir).unwrap();
            let manifest = r#"{"project":"T","version":"1","specifications":[]}"#;
            std::fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

            // Should return Ok(()) with "No eligible specifications" message
            let res = run(path).await;
            assert!(res.is_ok());
        }
    }

    mod when_checking_workspace_hygiene {
        use super::*;

        #[test]
        fn should_verify_if_workspace_is_sanitary() {
            let temp = tempdir().unwrap();
            let path = temp.path();
            let workspace = WorkspaceManager::new(path);

            // Not a git repo -> sanitary
            assert!(check_workspace_sanitary(&workspace).is_ok());

            // Init git
            let _ = std::process::Command::new("git")
                .arg("init")
                .current_dir(path)
                .output();

            // Sanitary repo
            assert!(check_workspace_sanitary(&workspace).is_ok());

            // Dirty repo
            std::fs::write(path.join("dirty.txt"), "dirty").unwrap();
            assert!(check_workspace_sanitary(&workspace).is_err());
        }

        #[tokio::test]
        async fn should_fail_to_run_priority_command_if_workspace_is_dirty() {
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();

            // Init git and make it dirty
            let _ = std::process::Command::new("git")
                .arg("init")
                .current_dir(&path)
                .output();
            std::fs::write(path.join("dirty.txt"), "dirty").unwrap();

            let res = run(path).await;
            assert!(res.is_err());
            assert!(res.unwrap_err().to_string().contains("⚠"));
        }
    }
}

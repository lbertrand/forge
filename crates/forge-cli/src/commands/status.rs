use anyhow::Result;
use console::style;
use forge_core::pure::task_machine::BlueprintStatus;
use forge_core::registry::{self, TaskStatus};
use std::path::{Path, PathBuf};

pub fn run(cwd: PathBuf) -> Result<()> {
    let manifest_path = cwd.join("forge/registry/manifest.json");
    let manifest = registry::read_manifest(&manifest_path)?;

    println!(
        "{}",
        style("Forge Production Dashboard")
            .bold()
            .underlined()
            .cyan()
    );
    println!("Project: {}", style(&manifest.project).bold());
    println!(
        "Phase:   {}",
        style(manifest.compute_status(&cwd)?).magenta()
    );
    println!();

    let data = get_dashboard_data(&cwd, &manifest)?;

    // 1. Production Focus
    if let Some(spec) = data.production_focus {
        println!("{}", style("PRODUCTION FOCUS").bold().yellow());
        display_spec_detail(&cwd, &spec)?;
        println!();
    }

    // 2. Active Backlog
    if !data.backlog.is_empty() {
        println!("{}", style("ACTIVE BACKLOG").bold().dim());
        for spec in data.backlog {
            let status = spec.compute_status(&cwd)?;
            println!(
                "  - [{}] {}: {}",
                spec.id,
                spec.title,
                format_status(&status.to_string())
            );
        }
        println!();
    }

    // 3. Strategic & Guiding
    if !data.strategic.is_empty() {
        println!("{}", style("STRATEGIC & GUIDING").bold().blue().dim());
        for spec in data.strategic {
            let status = spec.compute_status(&cwd)?;
            println!(
                "  - [{}] {}: {}",
                spec.id,
                spec.title,
                format_status(&status.to_string())
            );
        }
        println!();
    }

    // 4. Verified / Completed
    if !data.completed.is_empty() {
        println!("{}", style("VERIFIED & COMPLETED").bold().green().dim());
        for spec in data.completed {
            println!(
                "  {} [{}] {}",
                style("✓").green().dim(),
                spec.id,
                style(spec.title).dim()
            );
        }
        println!();
    }

    Ok(())
}

struct DashboardData {
    production_focus: Option<registry::SpecificationEntry>,
    backlog: Vec<registry::SpecificationEntry>,
    strategic: Vec<registry::SpecificationEntry>,
    completed: Vec<registry::SpecificationEntry>,
}

fn get_dashboard_data(cwd: &Path, manifest: &registry::Manifest) -> Result<DashboardData> {
    let schedule = manifest.production_schedule.clone().unwrap_or_default();

    let mut active_with_blueprint = Vec::new();
    let mut strategic = Vec::new();
    let mut completed = Vec::new();

    for spec in &manifest.specifications {
        if spec.id == "S0000" {
            continue;
        }

        let status = spec.compute_status(cwd)?;

        if status == BlueprintStatus::Verified || status == BlueprintStatus::Deprecated {
            completed.push(spec.clone());
        } else if spec.blueprint.is_none() {
            strategic.push(spec.clone());
        } else {
            active_with_blueprint.push(spec.clone());
        }
    }

    // Sort active specs by schedule position
    active_with_blueprint.sort_by(|a, b| {
        let pos_a = schedule
            .iter()
            .position(|s| s == &a.id)
            .unwrap_or(usize::MAX);
        let pos_b = schedule
            .iter()
            .position(|s| s == &b.id)
            .unwrap_or(usize::MAX);
        if pos_a != pos_b {
            pos_a.cmp(&pos_b)
        } else {
            a.id.cmp(&b.id)
        }
    });

    // Strategic should be sorted by ID if not in schedule
    strategic.sort_by(|a, b| a.id.cmp(&b.id));

    let (production_focus, backlog) = if !active_with_blueprint.is_empty() {
        let (first, rest) = active_with_blueprint.split_first().unwrap();
        (Some(first.clone()), rest.to_vec())
    } else {
        (None, Vec::new())
    };

    Ok(DashboardData {
        production_focus,
        backlog,
        strategic,
        completed,
    })
}

fn display_spec_detail(cwd: &Path, spec: &registry::SpecificationEntry) -> Result<()> {
    let status = spec.compute_status(cwd)?;
    println!(
        "- [{}] {}: {}",
        style(&spec.id).bold(),
        style(&spec.title).bold(),
        format_status(&status.to_string())
    );

    if let Some(blueprint_id) = &spec.blueprint {
        let blueprint_path = cwd.join(format!(
            "forge/registry/blueprints/{}/manifest.json",
            blueprint_id
        ));
        if let Ok(blueprint) = registry::read_blueprint(&blueprint_path) {
            let mut active_tasks = Vec::new();
            let mut completed_tasks = 0;

            for task_id in blueprint.tasks {
                let task_path = cwd.join(format!(
                    "forge/registry/blueprints/{}/tasks/{}.json",
                    blueprint_id, task_id
                ));
                if let Ok(task) = registry::read_task(&task_path) {
                    if task.status == TaskStatus::Completed {
                        completed_tasks += 1;
                    } else {
                        active_tasks.push(task);
                    }
                }
            }

            println!(
                "  └─ Blueprint: {} ({} completed)",
                blueprint.title,
                style(completed_tasks).green()
            );

            for task in active_tasks {
                println!(
                    "     {} [Task] {}: {}",
                    style("├─").dim(),
                    task.id,
                    format_status(&task.status.to_string())
                );
            }
        }
    }
    Ok(())
}

fn format_status(status: &str) -> String {
    match status {
        "COMPLETED" | "VERIFIED" => style(status).green().to_string(),
        "IN_PROGRESS" | "IMPLEMENTATION" => style(status).yellow().to_string(),
        "REVIEW" => style(status).magenta().to_string(),
        "READY" | "APPROVED" => style(status).cyan().to_string(),
        "DEPRECATED" => style(status).dim().to_string(),
        "STUCK" | "DEAD-LETTER" | "MISSING" => style(status).red().bold().to_string(),
        _ => status.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::registry::{Manifest, SpecificationEntry};
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_get_dashboard_data_basic() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        let manifest = Manifest {
            project: "Test".to_string(),
            version: "1".to_string(),
            production_schedule: Some(vec!["S2".to_string()]),
            specifications: vec![
                SpecificationEntry {
                    id: "S1".to_string(),
                    title: "S1".to_string(),
                    file: "S1.md".to_string(),
                    blueprint: Some("B1".to_string()),
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S2".to_string(),
                    title: "S2".to_string(),
                    file: "S2.md".to_string(),
                    blueprint: Some("B2".to_string()),
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S3".to_string(),
                    title: "Strategic".to_string(),
                    file: "S3.md".to_string(),
                    blueprint: None,
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S0000".to_string(),
                    title: "Vision".to_string(),
                    file: "S0.md".to_string(),
                    blueprint: None,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        // Create mock files so compute_status works
        fs::write(path.join("S1.md"), "# S1\nStatus: APPROVED").unwrap();
        fs::write(path.join("S2.md"), "# S2\nStatus: APPROVED").unwrap();
        fs::write(path.join("S3.md"), "# S3\nStatus: APPROVED").unwrap();

        let data = get_dashboard_data(path, &manifest).unwrap();

        // S2 is in schedule, so it's first
        assert_eq!(data.production_focus.unwrap().id, "S2");
        assert_eq!(data.backlog.len(), 1);
        assert_eq!(data.backlog[0].id, "S1");
        assert_eq!(data.strategic.len(), 1);
        assert_eq!(data.strategic[0].id, "S3");
        // S0000 should be ignored
        assert!(!data.strategic.iter().any(|s| s.id == "S0000"));
    }

    #[test]
    fn test_get_dashboard_data_complex() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        let manifest = Manifest {
            production_schedule: Some(vec!["S1".to_string()]),
            specifications: vec![
                SpecificationEntry {
                    id: "S1".to_string(),
                    file: "S1.md".to_string(),
                    blueprint: Some("B1".to_string()),
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S2".to_string(),
                    file: "S2.md".to_string(),
                    blueprint: Some("B2".to_string()),
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S3".to_string(),
                    file: "S3.md".to_string(),
                    blueprint: Some("B3".to_string()),
                    status: Some(BlueprintStatus::Verified),
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S4".to_string(),
                    file: "S4.md".to_string(),
                    blueprint: Some("B4".to_string()),
                    status: Some(BlueprintStatus::Deprecated),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        fs::write(path.join("S1.md"), "# S1\nStatus: IMPLEMENTATION").unwrap();
        fs::write(path.join("S2.md"), "# S2\nStatus: APPROVED").unwrap();
        fs::write(path.join("S3.md"), "# S3\nStatus: VERIFIED").unwrap();
        fs::write(path.join("S4.md"), "# S4\nStatus: DEPRECATED").unwrap();

        let data = get_dashboard_data(path, &manifest).unwrap();

        assert_eq!(data.production_focus.unwrap().id, "S1");
        assert_eq!(data.backlog.len(), 1);
        assert_eq!(data.backlog[0].id, "S2");
        assert_eq!(data.completed.len(), 2);
        assert!(data.completed.iter().any(|s| s.id == "S3"));
        assert!(data.completed.iter().any(|s| s.id == "S4"));
    }

    #[test]
    fn test_get_dashboard_data_empty() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let manifest = Manifest::default();
        let data = get_dashboard_data(path, &manifest).unwrap();
        assert!(data.production_focus.is_none());
        assert!(data.backlog.is_empty());
        assert!(data.strategic.is_empty());
        assert!(data.completed.is_empty());
    }

    #[test]
    fn test_get_dashboard_data_strategic_sorting() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        let manifest = Manifest {
            specifications: vec![
                SpecificationEntry {
                    id: "S2".to_string(),
                    file: "S2.md".to_string(),
                    blueprint: None,
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S1".to_string(),
                    file: "S1.md".to_string(),
                    blueprint: None,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        fs::write(path.join("S1.md"), "# S1\nStatus: APPROVED").unwrap();
        fs::write(path.join("S2.md"), "# S2\nStatus: APPROVED").unwrap();

        let data = get_dashboard_data(path, &manifest).unwrap();
        // Strategic should be sorted by ID if not in schedule
        assert_eq!(data.strategic[0].id, "S1");
        assert_eq!(data.strategic[1].id, "S2");
    }

    #[test]
    fn test_get_dashboard_data_status_fail() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let manifest = Manifest {
            specifications: vec![SpecificationEntry {
                id: "S1".to_string(),
                file: "nonexistent.md".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        // Should return Err because file is missing
        let data = get_dashboard_data(path, &manifest);
        assert!(data.is_err());
    }

    #[test]
    fn test_display_spec_detail_mock() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        let spec = SpecificationEntry {
            id: "S1".to_string(),
            title: "T1".to_string(),
            file: "S1.md".to_string(),
            blueprint: Some("B1".to_string()),
            ..Default::default()
        };

        fs::write(path.join("S1.md"), "# S1\nStatus: READY").unwrap();

        let b_dir = path.join("forge/registry/blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();

        let blueprint = forge_core::registry::Blueprint {
            id: "B1".to_string(),
            title: "B1 Title".to_string(),
            tasks: vec!["T1-1".to_string()],
            ..Default::default()
        };
        fs::write(
            b_dir.join("manifest.json"),
            serde_json::to_string(&blueprint).unwrap(),
        )
        .unwrap();

        let task = forge_core::registry::Task {
            id: "T1-1".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        fs::write(
            b_dir.join("tasks/T1-1.json"),
            serde_json::to_string(&task).unwrap(),
        )
        .unwrap();

        let res = display_spec_detail(path, &spec);
        assert!(res.is_ok());
    }

    #[test]
    fn test_display_spec_detail_missing_blueprint_manifest() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let spec = SpecificationEntry {
            id: "S1".to_string(),
            file: "S1.md".to_string(),
            blueprint: Some("B1".to_string()),
            ..Default::default()
        };
        fs::write(path.join("S1.md"), "# S1\nStatus: READY").unwrap();
        // Dir exists but no manifest.json
        fs::create_dir_all(path.join("forge/registry/blueprints/B1/tasks")).unwrap();

        let res = display_spec_detail(path, &spec);
        assert!(res.is_ok()); // Should gracefully skip blueprint details
    }

    #[test]
    fn test_display_spec_detail_missing_task_file() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let spec = SpecificationEntry {
            id: "S1".to_string(),
            file: "S1.md".to_string(),
            blueprint: Some("B1".to_string()),
            ..Default::default()
        };
        fs::write(path.join("S1.md"), "# S1\nStatus: READY").unwrap();

        let b_dir = path.join("forge/registry/blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();

        let blueprint = forge_core::registry::Blueprint {
            id: "B1".to_string(),
            tasks: vec!["T1-1".to_string()],
            ..Default::default()
        };
        fs::write(
            b_dir.join("manifest.json"),
            serde_json::to_string(&blueprint).unwrap(),
        )
        .unwrap();
        // Dir exists, manifest exists, but T1-1.json is missing

        let res = display_spec_detail(path, &spec);
        assert!(res.is_ok());
    }

    #[test]
    fn test_active_sorting_complex() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        let manifest = Manifest {
            production_schedule: Some(vec!["S3".to_string(), "S1".to_string()]),
            specifications: vec![
                SpecificationEntry {
                    id: "S1".to_string(),
                    file: "S1.md".to_string(),
                    blueprint: Some("B1".to_string()),
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S2".to_string(),
                    file: "S2.md".to_string(),
                    blueprint: Some("B2".to_string()),
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S3".to_string(),
                    file: "S3.md".to_string(),
                    blueprint: Some("B3".to_string()),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        fs::write(path.join("S1.md"), "# S1\nStatus: APPROVED").unwrap();
        fs::write(path.join("S2.md"), "# S2\nStatus: APPROVED").unwrap();
        fs::write(path.join("S3.md"), "# S3\nStatus: APPROVED").unwrap();

        let data = get_dashboard_data(path, &manifest).unwrap();
        // S3 is first in schedule
        assert_eq!(data.production_focus.unwrap().id, "S3");
        // Backlog should have S1 (next in schedule) and S2 (alphabetical since not in schedule)
        assert_eq!(data.backlog[0].id, "S1");
        assert_eq!(data.backlog[1].id, "S2");
    }

    #[test]
    fn test_format_status_all_variants() {
        let variants = vec![
            "COMPLETED",
            "VERIFIED",
            "IN_PROGRESS",
            "IMPLEMENTATION",
            "REVIEW",
            "READY",
            "APPROVED",
            "DEPRECATED",
            "STUCK",
            "DEAD-LETTER",
            "MISSING",
        ];
        for v in variants {
            let formatted = format_status(v);
            assert!(formatted.contains(v));
        }
        assert_eq!(format_status("UNKNOWN"), "UNKNOWN");
    }
}

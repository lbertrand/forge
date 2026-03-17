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

    let schedule = manifest.production_schedule.clone().unwrap_or_default();

    let mut active_with_blueprint = Vec::new();
    let mut strategic = Vec::new();
    let mut completed = Vec::new();

    for spec in &manifest.specifications {
        if spec.id == "S0000" {
            continue;
        }

        let status = spec.compute_status(&cwd)?;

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

    let (production_focus, backlog) = if !active_with_blueprint.is_empty() {
        let (first, rest) = active_with_blueprint.split_first().unwrap();
        (Some(first), rest)
    } else {
        (None, &[][..])
    };

    // 1. Production Focus (Single most important spec)
    if let Some(spec) = production_focus {
        println!("{}", style("PRODUCTION FOCUS").bold().yellow());
        display_spec_detail(&cwd, spec)?;
        println!();
    }

    // 2. Active Backlog (Other specs with blueprints)
    if !backlog.is_empty() {
        println!("{}", style("ACTIVE BACKLOG").bold().dim());
        for spec in backlog {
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

    // 3. Strategic & Guiding (Specs without blueprints)
    if !strategic.is_empty() {
        println!("{}", style("STRATEGIC & GUIDING").bold().blue().dim());
        for spec in strategic {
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
    if !completed.is_empty() {
        println!("{}", style("VERIFIED & COMPLETED").bold().green().dim());
        for spec in completed {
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

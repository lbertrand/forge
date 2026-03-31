pub mod gates;
pub mod modularity;
pub mod traceability;

#[cfg(test)]
mod tests;

use self::gates::run_gates;
use self::modularity::check_modularity;
use self::traceability::check_traceability;
use anyhow::{Result, anyhow};
use console::style;
use forge_core::registry::read_manifest;
use std::path::PathBuf;

pub async fn run(cwd: PathBuf) -> Result<()> {
    let manifest_json = cwd.join("forge/registry/manifest.json");
    let manifest_toon = cwd.join("forge/registry/manifest.toon");

    let manifest_path = if manifest_toon.exists() {
        manifest_toon
    } else if manifest_json.exists() {
        manifest_json
    } else {
        anyhow::bail!("Manifest not found in forge/registry/. Run 'forge init' first.");
    };
    let manifest = read_manifest(&manifest_path)?;

    println!(
        "{}",
        style("Quality Gate Review (Chief Active)")
            .bold()
            .underlined()
            .cyan()
    );
    println!("Project: {}", style(&manifest.project).bold());
    println!();

    // 1. Traceability & Spec Compliance
    println!("{}", style("1. COMPLIANCE & TRACEABILITY").bold().dim());
    let trace_report = check_traceability(&cwd)?;
    if trace_report.is_empty() {
        println!("  {} Traceability verified.", style("✓").green().dim());
    } else {
        for warning in &trace_report {
            println!("  {} {}", style("⚠").yellow(), warning);
        }
    }

    // 2. Modularity Compliance
    let modularity_res = check_modularity(&cwd, manifest.config.modularity.max_file_lines);
    match modularity_res {
        Ok(count) => println!(
            "  {} Modularity verified across {} files (SCALPEL, Limit: {} lines).",
            style("✓").green().dim(),
            count,
            manifest.config.modularity.max_file_lines
        ),
        Err(ref e) => println!("  {} {}", style("✘").red(), e),
    }
    println!();

    // 3. Mandated Quality Gates
    println!("{}", style("2. MANDATED QUALITY GATES").bold().dim());
    let gate_results = run_gates(&cwd, &manifest.config.gates)?;
    println!();

    // 4. Final Summary Dashboard
    println!("{}", style("3. REVIEW SUMMARY").bold().dim());
    let mut all_passed = modularity_res.is_ok() && trace_report.is_empty();
    let mut failure_count = 0;

    for res in &gate_results {
        if !res.success {
            all_passed = false;
            failure_count += 1;
        }
    }

    if all_passed {
        println!(
            "{}",
            style("✔ ALL QUALITY GATES PASSED. Task is ready for Director review.")
                .green()
                .bold()
        );
    } else {
        println!(
            "{}",
            style(format!(
                "✘ REVIEW FAILED. {} gates or checks failed.",
                failure_count
                    + if modularity_res.is_err() { 1 } else { 0 }
                    + if !trace_report.is_empty() { 1 } else { 0 }
            ))
            .red()
            .bold()
        );
        println!();
        println!("{}", style("FAILURE DETAILS:").bold().red());

        if !trace_report.is_empty() {
            println!("\n[{}]", style("TRACEABILITY").bold().red());
            for warning in trace_report {
                println!("  {} {}", style("⚠").yellow(), warning);
            }
        }

        if let Err(e) = modularity_res {
            println!("\n[{}]", style("MODULARITY").bold().red());
            println!("{}", e);
        }

        for res in gate_results {
            if !res.success {
                println!("\n[{}]", style(&res.name).bold().red());
                println!("Command: {}", style(&res.command).dim());
                println!("{}", res.output);
            }
        }

        return Err(anyhow!("Quality Gates failed"));
    }

    Ok(())
}

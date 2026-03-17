use anyhow::Result;
use console::style;
use forge_core::registry::GateDefinition;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

pub struct GateResult {
    pub name: String,
    pub success: bool,
    pub output: String,
    pub command: String,
    pub summary: Option<String>,
}

pub fn run_gates(cwd: &Path, gates: &BTreeMap<String, GateDefinition>) -> Result<Vec<GateResult>> {
    let mut results = Vec::new();

    for (name, gate) in gates {
        if gate.command == "NOT MANDATED" {
            continue;
        }

        print!("  {} Running Gate [{}]... ", style("→").yellow(), name);
        std::io::Write::flush(&mut std::io::stdout())?;

        let output = Command::new("sh")
            .arg("-c")
            .arg(&gate.command)
            .current_dir(cwd)
            .output()?;

        let success = output.status.success();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let combined_output = format!("STDOUT:\n{}\nSTDERR:\n{}", stdout, stderr);

        let mut summary = None;

        // Simple heuristic to extract results (e.g., coverage percentage)
        if name.contains("coverage") || gate.command.contains("tarpaulin") {
            if let Some(line) = stdout
                .lines()
                .find(|l| l.contains("coverage") && l.contains('%'))
            {
                summary = Some(line.trim().to_string());
            }
        } else if (name.contains("test") || gate.command.contains("cargo test"))
            && let Some(line) = stdout.lines().find(|l| l.contains("test result:"))
        {
            summary = Some(line.trim().to_string());
        }

        let status_text = if success {
            style("PASSED").green()
        } else {
            style("FAILED").red().bold()
        };

        if let Some(ref s) = summary {
            println!("{} ({})", status_text, style(s).dim());
        } else {
            println!("{}", status_text);
        }

        results.push(GateResult {
            name: name.clone(),
            success,
            output: combined_output,
            command: gate.command.clone(),
            summary,
        });
    }

    Ok(results)
}

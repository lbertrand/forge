use anyhow::Result;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use forge_core::registry::GateDefinition;
use console::style;

pub struct GateResult {
    pub name: String,
    pub success: bool,
    pub output: String,
    pub command: String,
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
        let combined_output = format!(
            "STDOUT:\n{}\nSTDERR:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );

        if success {
            println!("{}", style("PASSED").green());
        } else {
            println!("{}", style("FAILED").red().bold());
        }

        results.push(GateResult {
            name: name.clone(),
            success,
            output: combined_output,
            command: gate.command.clone(),
        });
    }
    
    Ok(results)
}

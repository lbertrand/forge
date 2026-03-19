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

        let mut success = output.status.success();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let combined_output = format!("STDOUT:\n{}\nSTDERR:\n{}", stdout, stderr);

        let mut summary = None;

        // Use manifest-driven pattern to extract results
        if let Some(pattern) = &gate.summary_line_pattern {
            if let Some(line) = stdout.lines().find(|l| l.contains(pattern)) {
                summary = Some(line.trim().to_string());

                // Parse percentage and verify against gate-specific threshold if configured
                if let Some(threshold) = gate.threshold
                    && let Some(pct) = extract_percentage(line)
                    && pct < threshold
                {
                    success = false;
                    summary = Some(format!(
                        "{} - BELOW THRESHOLD {:.2}%",
                        line.trim(),
                        threshold
                    ));
                }
            }
        } else if let Some(threshold) = gate.threshold {
            // Fallback for threshold without pattern (e.g. legacy config)
            if let Some(line) = stdout.lines().find(|l| l.contains('%')) {
                summary = Some(line.trim().to_string());
                if let Some(pct) = extract_percentage(line)
                    && pct < threshold
                {
                    success = false;
                    summary = Some(format!(
                        "{} - BELOW THRESHOLD {:.2}%",
                        line.trim(),
                        threshold
                    ));
                }
            }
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

fn extract_percentage(line: &str) -> Option<f64> {
    // Look for XX.XX% in the line, ignoring ANSI codes
    let mut current_num = String::new();
    let mut found_digit = false;

    for c in line.chars() {
        if c.is_ascii_digit() || c == '.' {
            current_num.push(c);
            found_digit = true;
        } else if c == '%' && found_digit {
            return current_num.parse::<f64>().ok();
        } else {
            current_num.clear();
            found_digit = false;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_percentage() {
        assert_eq!(extract_percentage("88.77% coverage"), Some(88.77));
        assert_eq!(extract_percentage("Total Coverage: 95.0%"), Some(95.0));
        assert_eq!(extract_percentage("Coverage: 100%"), Some(100.0));
        assert_eq!(extract_percentage("no percentage here"), None);
        assert_eq!(extract_percentage("Coverage is 0.00%"), Some(0.0));
    }
}

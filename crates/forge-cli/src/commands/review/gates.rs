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

        let gate_result = process_gate_output(
            name,
            gate,
            output.status.success(),
            &output.stdout,
            &output.stderr,
        );

        let status_text = if gate_result.success {
            style("PASSED").green()
        } else {
            style("FAILED").red().bold()
        };

        if let Some(ref s) = gate_result.summary {
            println!("{} ({})", status_text, style(s).dim());
        } else {
            println!("{}", status_text);
        }

        results.push(gate_result);
    }

    Ok(results)
}

pub fn process_gate_output(
    name: &str,
    gate: &GateDefinition,
    initial_success: bool,
    stdout_raw: &[u8],
    stderr_raw: &[u8],
) -> GateResult {
    let mut success = initial_success;
    let stdout = String::from_utf8_lossy(stdout_raw);
    let stderr = String::from_utf8_lossy(stderr_raw);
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

    GateResult {
        name: name.to_string(),
        success,
        output: combined_output,
        command: gate.command.clone(),
        summary,
    }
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

    #[test]
    fn test_process_gate_output() {
        let gate = GateDefinition {
            command: "cargo test".to_string(),
            threshold: Some(95.0),
            summary_line_pattern: Some("test result:".to_string()),
            ..Default::default()
        };

        // Success case
        let res = process_gate_output("test", &gate, true, b"test result: ok. 10 passed;", b"");
        assert!(res.success);
        assert_eq!(res.summary, Some("test result: ok. 10 passed;".to_string()));

        // Coverage success
        let cov_gate = GateDefinition {
            command: "llvm-cov".to_string(),
            threshold: Some(80.0),
            summary_line_pattern: Some("%".to_string()),
            ..Default::default()
        };
        let res = process_gate_output(
            "coverage",
            &cov_gate,
            true,
            b"88.29% coverage, 100/113 lines",
            b"",
        );
        assert!(res.success);
        assert_eq!(
            res.summary,
            Some("88.29% coverage, 100/113 lines".to_string())
        );

        // Coverage failure (below threshold)
        let fail_gate = GateDefinition {
            command: "llvm-cov".to_string(),
            threshold: Some(95.0),
            summary_line_pattern: Some("%".to_string()),
            ..Default::default()
        };
        let res = process_gate_output(
            "coverage",
            &fail_gate,
            true,
            b"88.29% coverage, 100/113 lines",
            b"",
        );
        assert!(!res.success);
        assert!(res.summary.unwrap().contains("BELOW THRESHOLD 95.00%"));
    }

    #[test]
    fn test_process_gate_output_fallback_threshold() {
        let gate = GateDefinition {
            command: "some-command".to_string(),
            threshold: Some(90.0),
            summary_line_pattern: None, // Trigger fallback
            ..Default::default()
        };

        // Success case
        let res = process_gate_output("gate", &gate, true, b"Results: 95.5% success", b"");
        assert!(res.success);
        assert_eq!(res.summary, Some("Results: 95.5% success".to_string()));

        // Failure case
        let res = process_gate_output("gate", &gate, true, b"Results: 88.0% success", b"");
        assert!(!res.success);
        assert!(res.summary.unwrap().contains("BELOW THRESHOLD 90.00%"));

        // No percentage found
        let res = process_gate_output("gate", &gate, true, b"no numbers here", b"");
        assert!(res.success);
        assert_eq!(res.summary, None);
    }
}

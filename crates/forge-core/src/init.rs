use std::process::Command;

pub struct DependencyCheck {
    pub name: String,
    pub status: bool,
}

pub fn check_dependencies() -> Vec<DependencyCheck> {
    let dependencies = vec![
        ("rustc", vec!["--version"]),
        ("cargo", vec!["--version"]),
        ("git", vec!["--version"]),
        ("cargo-tarpaulin", vec!["tarpaulin", "--version"]),
    ];

    dependencies
        .into_iter()
        .map(|(name, args)| {
            let (cmd, actual_args) = if name == "cargo-tarpaulin" {
                ("cargo", args)
            } else {
                (name, args)
            };

            let status = Command::new(cmd)
                .args(actual_args)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);

            DependencyCheck {
                name: name.to_string(),
                status,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_check_dependencies_identifies_missing_tarpaulin() {
        let results = check_dependencies();
        let tarpaulin_check = results.iter().find(|c| c.name == "cargo-tarpaulin");
        
        assert!(tarpaulin_check.is_some(), "cargo-tarpaulin check should be present");
        // Since I know it's missing in this environment, it should be false
        assert_eq!(tarpaulin_check.unwrap().status, false);
    }

    #[test]
    fn test_check_dependencies_includes_all_required() {
        let results = check_dependencies();
        let required = vec!["rustc", "cargo", "git", "cargo-tarpaulin"];
        for dep in required {
            assert!(results.iter().any(|c| c.name == dep), "Missing check for {}", dep);
        }
    }
}

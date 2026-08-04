use anyhow::{Result, anyhow};
use std::path::Path;

#[derive(serde::Serialize, Debug, PartialEq, Clone, Default)]
pub struct ModularityReport {
    pub line_count: usize,
}

pub struct ModularityValidator;

impl ModularityValidator {
    /// A marker ending in `_` is matched as a prefix on the filename stem
    /// (e.g. Python's `test_`); any other marker is matched as a suffix
    /// (e.g. `_test`, `.test`, `Test`). Driven by `config.modularity.test_filename_markers`
    /// so callers can adapt detection to their stack without a code change.
    fn has_test_filename(name: &str, markers: &[String]) -> bool {
        let stem = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(name);
        markers.iter().any(|marker| {
            if marker.ends_with('_') {
                stem.starts_with(marker.as_str())
            } else {
                stem.ends_with(marker.as_str())
            }
        })
    }

    pub fn check_file_health(
        path: &Path,
        limit: usize,
        test_limit: usize,
        test_directories: &[String],
        test_filename_markers: &[String],
    ) -> Result<ModularityReport> {
        if !path.exists() {
            return Err(anyhow!("File not found: {:?}", path));
        }
        let content = std::fs::read_to_string(path)?;
        let line_count = content.lines().count();

        let is_test = {
            let has_test_dir = path.components().any(|c| {
                if let std::path::Component::Normal(s) = c {
                    s.to_str()
                        .map(|s| test_directories.iter().any(|d| d == s))
                        .unwrap_or(false)
                } else {
                    false
                }
            });

            let has_test_filename = path
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| Self::has_test_filename(n, test_filename_markers))
                .unwrap_or(false);

            has_test_dir || has_test_filename
        };

        let effective_limit = if is_test { test_limit } else { limit };

        if line_count > effective_limit {
            anyhow::bail!(
                "SCALPEL modularity violation: File {:?} has {} lines (Limit: {}). Decomposition required (RE-33).",
                path,
                line_count,
                effective_limit
            );
        }

        Ok(ModularityReport { line_count })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::manifest::{default_test_directories, default_test_filename_markers};
    use std::io::Write;
    use tempfile::tempdir;

    fn write_file(dir: &Path, rel: &str, lines: usize) -> std::path::PathBuf {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        let mut f = std::fs::File::create(&path).unwrap();
        for i in 0..lines {
            writeln!(f, "line {}", i).unwrap();
        }
        path
    }

    mod when_checking_non_rust_test_files {
        use super::*;

        #[test]
        fn should_apply_test_limit_to_python_prefix_convention() {
            let dir = tempdir().unwrap();
            let path = write_file(dir.path(), "test_foo.py", 600);
            let report = ModularityValidator::check_file_health(
                &path,
                500,
                1500,
                &default_test_directories(),
                &default_test_filename_markers(),
            )
            .unwrap();
            assert_eq!(report.line_count, 600);
        }

        #[test]
        fn should_apply_test_limit_to_python_suffix_convention() {
            let dir = tempdir().unwrap();
            let path = write_file(dir.path(), "foo_test.py", 600);
            let report = ModularityValidator::check_file_health(
                &path,
                500,
                1500,
                &default_test_directories(),
                &default_test_filename_markers(),
            )
            .unwrap();
            assert_eq!(report.line_count, 600);
        }

        #[test]
        fn should_apply_test_limit_to_js_dot_test_convention() {
            let dir = tempdir().unwrap();
            let path = write_file(dir.path(), "foo.test.ts", 600);
            let report = ModularityValidator::check_file_health(
                &path,
                500,
                1500,
                &default_test_directories(),
                &default_test_filename_markers(),
            )
            .unwrap();
            assert_eq!(report.line_count, 600);
        }

        #[test]
        fn should_apply_test_limit_to_go_suffix_convention() {
            let dir = tempdir().unwrap();
            let path = write_file(dir.path(), "foo_test.go", 600);
            let report = ModularityValidator::check_file_health(
                &path,
                500,
                1500,
                &default_test_directories(),
                &default_test_filename_markers(),
            )
            .unwrap();
            assert_eq!(report.line_count, 600);
        }

        #[test]
        fn should_apply_test_limit_to_jvm_test_suffix_convention() {
            let dir = tempdir().unwrap();
            let path = write_file(dir.path(), "FooTest.java", 600);
            let report = ModularityValidator::check_file_health(
                &path,
                500,
                1500,
                &default_test_directories(),
                &default_test_filename_markers(),
            )
            .unwrap();
            assert_eq!(report.line_count, 600);
        }

        #[test]
        fn should_apply_test_limit_inside_generic_spec_directory() {
            let dir = tempdir().unwrap();
            let path = write_file(dir.path(), "spec/foo_spec.rb", 600);
            let report = ModularityValidator::check_file_health(
                &path,
                500,
                1500,
                &default_test_directories(),
                &default_test_filename_markers(),
            )
            .unwrap();
            assert_eq!(report.line_count, 600);
        }

        #[test]
        fn should_reject_oversized_production_python_file() {
            let dir = tempdir().unwrap();
            let path = write_file(dir.path(), "foo.py", 600);
            let result = ModularityValidator::check_file_health(
                &path,
                500,
                1500,
                &default_test_directories(),
                &default_test_filename_markers(),
            );
            assert!(result.is_err());
        }
    }
}

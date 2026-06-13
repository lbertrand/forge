use crate::registry::{GateDefinition, Manifest};
use crate::validator::protocol::ProtocolValidator;
use crate::validator::purity::PurityValidator;
use std::fs;
use tempfile::tempdir;

mod when_checking_purity {
    use super::*;

    #[test]
    fn should_succeed_on_valid_pure_files_and_fail_on_forbidden_patterns() {
        let temp = tempdir().unwrap();
        let project_root = temp.path();
        let forge_dir = project_root.join("forge");
        let pure_dir = project_root.join("crates/forge-core/src/pure");
        fs::create_dir_all(&pure_dir).unwrap();
        fs::create_dir_all(forge_dir.join("registry")).unwrap();

        let mut manifest = Manifest::default();
        manifest.config.purity = Some(crate::registry::manifest::PurityConfig {
            pure_directories: vec!["crates/forge-core/src/pure".to_string()],
            forbidden_patterns: vec!["std::fs".to_string()],
            extensions: vec!["rs".to_string()],
        });
        fs::write(
            forge_dir.join("registry/manifest.json"),
            serde_json::to_string(&manifest).unwrap(),
        )
        .unwrap();

        // 1. Valid pure file
        fs::write(
            pure_dir.join("lib.rs"),
            "fn add(a: i32, b: i32) -> i32 { a + b }",
        )
        .unwrap();
        assert!(PurityValidator::check(project_root, None).is_ok());

        // 2. Invalid pure file
        fs::write(pure_dir.join("impure.rs"), "use std::fs;").unwrap();
        assert!(PurityValidator::check(project_root, None).is_err());
    }

    #[test]
    fn should_succeed_when_pure_directory_does_not_exist() {
        let temp = tempdir().unwrap();
        let project_root = temp.path();
        let forge_dir = project_root.join("forge");
        fs::create_dir_all(forge_dir.join("registry")).unwrap();

        let mut manifest = Manifest::default();
        manifest.config.purity = Some(crate::registry::manifest::PurityConfig {
            pure_directories: vec!["non_existent".to_string()],
            forbidden_patterns: vec!["std::fs".to_string()],
            extensions: vec!["rs".to_string()],
        });
        fs::write(
            project_root.join("forge/registry/manifest.json"),
            serde_json::to_string(&manifest).unwrap(),
        )
        .unwrap();

        assert!(PurityValidator::check(project_root, None).is_ok());
    }

    #[test]
    fn should_fail_when_pure_file_is_unreadable() {
        #[cfg(unix)]
        {
            let temp = tempdir().unwrap();
            let project_root = temp.path();
            let forge_dir = project_root.join("forge");
            let pure_dir = project_root.join("crates/forge-core/src/pure");
            fs::create_dir_all(&pure_dir).unwrap();
            fs::create_dir_all(forge_dir.join("registry")).unwrap();

            let path = pure_dir.join("unreadable.rs");
            fs::write(&path, "content").unwrap();

            let mut manifest = Manifest::default();
            manifest.config.purity = Some(crate::registry::manifest::PurityConfig {
                pure_directories: vec!["crates/forge-core/src/pure".to_string()],
                forbidden_patterns: vec!["std::fs".to_string()],
                extensions: vec!["rs".to_string()],
            });
            fs::write(
                forge_dir.join("registry/manifest.json"),
                serde_json::to_string(&manifest).unwrap(),
                )
            .unwrap();

            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&path).unwrap().permissions();
            perms.set_mode(0o000);
            std::fs::set_permissions(&path, perms).unwrap();

            assert!(PurityValidator::check(project_root, None).is_err());
        }
    }
}

mod when_validating_protocol {
    use super::*;

    #[test]
    fn should_pass_validation_when_no_gates_defined_and_fail_when_coverage_falls_below_threshold() {
        let temp = tempdir().unwrap();
        let project_root = temp.path();
        let forge_dir = project_root.join("forge");
        let reg_dir = forge_dir.join("registry");
        fs::create_dir_all(&reg_dir).unwrap();

        let manifest = Manifest::default();
        crate::registry::write_manifest(&reg_dir.join("manifest.json"), &manifest).unwrap();

        let validator = ProtocolValidator::new(project_root, &forge_dir);
        // Should pass if no coverage gate defined
        assert!(validator.validate("T01", "cargo test", None).is_ok());

        // Setup manifest with coverage gate
        let mut manifest = Manifest::default();
        manifest.config.gates.insert(
            "coverage".to_string(),
            GateDefinition {
                command: "llvm-cov".to_string(),
                threshold: Some(95.0),
                ..Default::default()
            },
        );
        crate::registry::write_manifest(&reg_dir.join("manifest.json"), &manifest).unwrap();

        // Create mock LCOV with low coverage (50%)
        let target_dir = project_root.join("target");
        std::fs::create_dir_all(&target_dir).unwrap();
        std::fs::write(
            target_dir.join("lcov.info"),
            "SF:test.rs\nDA:1,1\nSF:test2.rs\nDA:1,0\nend_of_record",
        )
        .unwrap();

        assert!(validator.validate("T01", "llvm-cov", None).is_err());
    }
}

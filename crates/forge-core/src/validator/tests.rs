use super::*;
use crate::audit::AuditEntry;
use crate::registry::{GateDefinition, Manifest};
use tempfile::tempdir;

#[test]
fn test_specification_validator_validate_markdown() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("spec.md");
    let root = temp.path();

    let content = r#"
## 2. FUNCTIONAL REQUIREMENTS
- Ubiquitous: The system shall do X.
- The system shall invalid requirement.
- Descriptive note (ignore this).

## 3. VERIFICATION-FIRST DESIGN
### 3.1 Edge Case Catalog
- **GIVEN** A **WHEN** B **THEN** C
- GIVEN D WHEN E (Incomplete)

### 3.2 Provable Properties
- The system shall maintain state (ignore this because it's in 3.2).
"#;
    std::fs::write(&path, content).unwrap();

    let report = SpecificationValidator::validate_markdown(&path, false, root).unwrap();
    assert_eq!(report.ears_warnings.len(), 1);
    assert!(report.ears_warnings[0].contains("line 4"));
    assert_eq!(report.bdd_warnings.len(), 1);
    assert!(report.bdd_warnings[0].contains("(line 10)"));
}

#[test]
fn test_verify_ears_requirement() {
    assert!(
        SpecificationValidator::verify_ears_requirement("Ubiquitous: The system shall work.")
            .is_ok()
    );
    assert!(SpecificationValidator::verify_ears_requirement("Invalid syntax").is_err());
}

#[test]
fn test_verify_bdd_scenario() {
    assert!(SpecificationValidator::verify_bdd_scenario("GIVEN a WHEN b THEN c").is_ok());
    assert!(SpecificationValidator::verify_bdd_scenario("GIVEN a THEN c").is_err());
    assert!(SpecificationValidator::verify_bdd_scenario("Not a BDD").is_ok()); // Should return Ok if not starting with GIVEN
}

#[test]
fn test_check_bdd_scenarios() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("spec.md");
    let root = temp.path();

    // 1. Success
    std::fs::write(
        &path,
        "## 3. VERIFICATION-FIRST DESIGN\n### 3.1 Edge Case Catalog\n- GIVEN a WHEN b THEN c",
    )
    .unwrap();
    assert!(SpecificationValidator::check_bdd_scenarios(&path, root).is_ok());

    // 2. Failure (Missing WHEN)
    std::fs::write(
        &path,
        "## 3. VERIFICATION-FIRST DESIGN\n### 3.1 Edge Case Catalog\n- GIVEN a THEN c",
    )
    .unwrap();
    assert!(SpecificationValidator::check_bdd_scenarios(&path, root).is_err());
}

#[test]
fn test_find_line_number() {
    use self::specification::find_line_number;
    let content = "line1\nline2\nline3";
    assert_eq!(find_line_number(content, "line2"), Some(2));
    assert_eq!(find_line_number(content, "missing"), None);
}

#[test]
fn test_modularity_validator() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("test.rs");

    // 1. Missing file
    assert!(ModularityValidator::check_file_health(&path, 500, 500).is_err());

    // 2. Valid file
    std::fs::write(&path, "struct A;\n\nenum B { C }\nfn d() {}\nimpl A {}").unwrap();
    let report = ModularityValidator::check_file_health(&path, 500, 500).unwrap();
    assert_eq!(report.line_count, 5);
    assert_eq!(report.structs, 1);
    assert_eq!(report.enums, 1);
    assert_eq!(report.functions, 1);
    assert_eq!(report.impls, 1);

    // 3. Line limit violation
    let content = "fn test() {}\n".repeat(501);
    std::fs::write(&path, content).unwrap();
    assert!(ModularityValidator::check_file_health(&path, 500, 500).is_err());
}

#[test]
fn test_coverage_validator() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("coverage.lcov");

    // 1. Missing file
    assert!(CoverageValidator::parse_lcov(&temp.path().join("missing")).is_err());

    // 2. Valid
    let content = "TN:\nSF:src/lib.rs\nLF:10\nLH:8\nend_of_record\n";
    std::fs::write(&path, content).unwrap();
    let report = CoverageValidator::parse_lcov(&path).unwrap();
    assert_eq!(report.percentage, 80.0);

    // 3. Malformed LCOV (missing LF/LH)
    std::fs::write(&path, "TN:\nSF:src/lib.rs\nend_of_record\n").unwrap();
    let report = CoverageValidator::parse_lcov(&path).unwrap();
    assert_eq!(report.total_lines, 0);
}

#[test]
fn test_coverage_validator_invalid_parse() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("invalid.lcov");
    std::fs::write(&path, "LF:NaN\nLH:NaN").unwrap();
    let report = CoverageValidator::parse_lcov(&path).unwrap();
    assert_eq!(report.total_lines, 0);
    assert_eq!(report.percentage, 0.0);
}

#[test]
fn test_specification_validator_ears_errors() {
    // Test various EARS syntax errors
    assert!(
        SpecificationValidator::verify_ears_requirement("When X happens, the system shall Y")
            .is_err()
    ); // Missing keyword prefix
    assert!(
        SpecificationValidator::verify_ears_requirement("Ubiquitous: The system will do X")
            .is_err()
    ); // Missing "shall"
    assert!(
        SpecificationValidator::verify_ears_requirement("Event-driven: If X, system should Y")
            .is_err()
    ); // Wrong terminology
}

#[test]
fn test_mutation_validator() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("mutation.json");

    // 1. Valid
    let content = r#"{"total_mutants": 100, "caught": 9, "missed": 1}"#;
    std::fs::write(&path, content).unwrap();
    let report = MutationValidator::parse_summary(&path).unwrap();
    assert_eq!(report.percentage, 9.0);

    // 2. Missing file
    assert!(MutationValidator::parse_summary(&temp.path().join("missing.json")).is_err());

    // 3. Malformed JSON
    std::fs::write(&path, "{ invalid").unwrap();
    assert!(MutationValidator::parse_summary(&path).is_err());
}

#[test]
fn test_mutation_validator_invalid_json() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("invalid.json");
    std::fs::write(&path, r#"{"total_mutants": "invalid"}"#).unwrap();
    assert!(MutationValidator::parse_summary(&path).is_err());
}

#[test]
fn test_mutation_validator_zero_total() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("zero.json");
    std::fs::write(&path, r#"{"total_mutants": 0, "caught": 0}"#).unwrap();
    let report = MutationValidator::parse_summary(&path).unwrap();
    assert_eq!(report.total_mutants, 0);
    assert_eq!(report.percentage, 0.0);
}

#[test]
fn test_purity_validator() {
    let temp = tempdir().unwrap();
    let project_root = temp.path();
    let forge_dir = project_root.join("forge/registry");
    std::fs::create_dir_all(&forge_dir).unwrap();

    let mut manifest = Manifest::default();
    manifest.config.purity = Some(crate::registry::PurityConfig {
        pure_directories: vec!["src/pure".to_string()],
        forbidden_patterns: vec!["std::fs".to_string()],
        extensions: vec![".rs".to_string()],
    });
    std::fs::write(
        project_root.join("forge/registry/manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    let pure_dir = project_root.join("src/pure");
    std::fs::create_dir_all(&pure_dir).unwrap();

    // 1. Valid pure file
    std::fs::write(
        pure_dir.join("lib.rs"),
        "fn add(a: i32, b: i32) -> i32 { a + b }",
    )
    .unwrap();
    assert!(PurityValidator::check(project_root).is_ok());

    // 2. Invalid pure file
    std::fs::write(pure_dir.join("impure.rs"), "use std::fs;").unwrap();
    assert!(PurityValidator::check(project_root).is_err());
}

#[test]
fn test_purity_validator_missing_dir() {
    let temp = tempdir().unwrap();
    let project_root = temp.path();
    let forge_dir = project_root.join("forge/registry");
    std::fs::create_dir_all(&forge_dir).unwrap();

    let mut manifest = Manifest::default();
    manifest.config.purity = Some(crate::registry::PurityConfig {
        pure_directories: vec!["src/missing".to_string()],
        forbidden_patterns: vec!["std::fs".to_string()],
        extensions: vec![".rs".to_string()],
    });
    std::fs::write(
        project_root.join("forge/registry/manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    assert!(PurityValidator::check(project_root).is_ok());
}

#[test]
fn test_purity_validator_unreadable() {
    #[cfg(unix)]
    {
        let temp = tempdir().unwrap();
        let project_root = temp.path();

        let forge_dir = project_root.join("forge/registry");
        std::fs::create_dir_all(&forge_dir).unwrap();

        let mut manifest = Manifest::default();
        manifest.config.purity = Some(crate::registry::PurityConfig {
            pure_directories: vec!["src/pure".to_string()],
            forbidden_patterns: vec!["forbidden".to_string()],
            extensions: vec![".rs".to_string()],
        });
        std::fs::write(
            forge_dir.join("manifest.json"),
            serde_json::to_string(&manifest).unwrap(),
        )
        .unwrap();

        let pure_dir = project_root.join("src/pure");
        std::fs::create_dir_all(&pure_dir).unwrap();

        let path = pure_dir.join("unreadable.rs");
        std::fs::write(&path, "test").unwrap();

        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&path).unwrap().permissions();
        perms.set_mode(0o000);
        std::fs::set_permissions(&path, perms).unwrap();

        assert!(PurityValidator::check(project_root).is_err());
    }
}

#[test]
fn test_validate_task() {
    let temp = tempdir().unwrap();
    let project_root = temp.path();

    let blueprint_dir = project_root.join("forge/registry/blueprints/B1/tasks");
    std::fs::create_dir_all(&blueprint_dir).unwrap();
    let task_path = blueprint_dir.join("T1.json");

    let task = crate::registry::Task {
        id: "T1".to_string(),
        ears_requirements: vec![
            "Ubiquitous: The system shall work.".to_string(),
            "The system shall invalid requirement.".to_string(),
        ],
        bdd_scenarios: vec![
            "GIVEN a WHEN b THEN c".to_string(),
            "GIVEN invalid".to_string(),
        ],
        ..Default::default()
    };
    let task_json = serde_json::json!({
        "id": task.id,
        "blueprint": task.blueprint,
        "specification": task.specification,
        "title": task.title,
        "ears_requirements": task.ears_requirements,
        "bdd_scenarios": task.bdd_scenarios,
        "status": "PENDING"
    });
    std::fs::write(&task_path, serde_json::to_string(&task_json).unwrap()).unwrap();

    let report = SpecificationValidator::validate_task(&task, &task_path, project_root).unwrap();
    assert_eq!(report.ears_warnings.len(), 1);
    assert_eq!(report.bdd_warnings.len(), 1);
}

#[test]
fn test_protocol_validator() {
    let temp = tempdir().unwrap();
    let project_root = temp.path();
    let forge_dir = project_root.join("forge");
    let audit_dir = forge_dir.join("_runtime/audit");
    std::fs::create_dir_all(&audit_dir).unwrap();

    // Create git repo for test
    let repo = git2::Repository::init(project_root).unwrap();
    let sig = repo.signature().unwrap();

    let entry1 = AuditEntry {
        timestamp_secs: 100,
        tool: "run_shell_command".to_string(),
        parameters: serde_json::json!({"command": "cargo test"}),
        result: serde_json::json!({"exit_code": 1}), // RED
        duration_ms: 10,
        global_id: Some("B0001-T01".to_string()),
        requirement_id: Some("RE-01".to_string()),
        caller: None,
    };
    let entry2 = AuditEntry {
        timestamp_secs: 200,
        tool: "run_shell_command".to_string(),
        parameters: serde_json::json!({"command": "cargo test"}),
        result: serde_json::json!({"exit_code": 0}), // GREEN
        duration_ms: 10,
        global_id: Some("B0001-T01".to_string()),
        requirement_id: Some("RE-01".to_string()),
        caller: None,
    };

    let log_path = audit_dir.join("audit.log");
    std::fs::write(
        &log_path,
        format!(
            "{}\n{}\n",
            serde_json::to_string(&entry1).unwrap(),
            serde_json::to_string(&entry2).unwrap()
        ),
    )
    .unwrap();

    // Create manifest.json
    let reg_dir = forge_dir.join("registry");
    std::fs::create_dir_all(&reg_dir).unwrap();
    let manifest = Manifest::default();
    std::fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    std::fs::write(project_root.join("commit.txt"), "test").unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("commit.txt")).unwrap();
    let tree_id = index.write_tree().unwrap();
    let _tree = repo.find_tree(tree_id).unwrap();
    let _ = repo
        .commit(Some("HEAD"), &sig, &sig, "feat(T01): test", &_tree, &[])
        .unwrap();

    // Setup manifest with no coverage gate
    let manifest = Manifest::default();
    crate::registry::write_manifest(&reg_dir.join("manifest.json"), &manifest).unwrap();

    let validator = ProtocolValidator::new(project_root, &forge_dir);
    // Should pass if no coverage gate defined
    assert!(validator.validate("T01", "cargo test").is_ok());

    // Setup manifest with coverage gate
    let mut manifest = Manifest::default();
    manifest.config.gates.insert(
        "coverage".to_string(),
        GateDefinition {
            command: "llvm-cov".to_string(),
            threshold: Some(90.0),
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

    assert!(validator.validate("T01", "llvm-cov").is_err());
}

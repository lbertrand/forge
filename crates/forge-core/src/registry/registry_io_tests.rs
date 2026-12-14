use crate::pure::task_machine::TaskStatus;
use crate::registry::blueprint::{get_blueprint_data, read_blueprint, write_blueprint};
use crate::registry::specification::{read_specification, write_specification};
use crate::registry::utils::read_registry;
use crate::registry::*;
use crate::sandbox::Sandbox;
use jsonschema::Validator;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use tempfile::{NamedTempFile, tempdir};

fn project_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn load_schema(name: &str) -> serde_json::Value {
    let path = project_root().join(format!("forge/assets/schemas/{name}.json"));
    let content = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("Failed to read schema file: {path:?}"));
    serde_json::from_str(&content)
        .unwrap_or_else(|_| panic!("Failed to parse JSON in schema: {path:?}"))
}

#[test]
fn test_specification_io_errors_exhaustive() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let reg_dir = root.join("forge/registry");
    std::fs::create_dir_all(&reg_dir).unwrap();

    // Test Case 1: Manifest exists, spec NOT in manifest
    let manifest = Manifest {
        specifications: vec![],
        ..Default::default()
    };
    std::fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    let res = crate::registry::specification::read_specification(root, "S1", None);
    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("not found in manifest")
    );

    // Test Case 2: Spec IN manifest, but file missing
    let manifest2 = Manifest {
        specifications: vec![SpecificationEntry {
            id: "S2".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };
    std::fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest2).unwrap(),
    )
    .unwrap();

    let res2 = crate::registry::specification::read_specification(root, "S2", None);
    assert!(res2.is_err());
    assert!(res2.unwrap_err().to_string().contains("not found at"));

    // Test Case 3: Spec IN manifest, file exists but UNREADABLE
    let spec_dir = reg_dir.join("specifications/S2");
    std::fs::create_dir_all(&spec_dir).unwrap();
    let spec_path = spec_dir.join("specification.md");
    std::fs::write(&spec_path, "content").unwrap();

    // Make file unreadable (permission denied)
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&spec_path).unwrap().permissions();
        perms.set_mode(0o000);
        std::fs::set_permissions(&spec_path, perms).unwrap();

        let res3 = crate::registry::specification::read_specification(root, "S2", None);
        assert!(res3.is_err());
        assert!(
            res3.unwrap_err()
                .to_string()
                .contains("Error reading spec file")
        );

        // Cleanup permissions so tempdir can be removed
        let mut perms = std::fs::metadata(&spec_path).unwrap().permissions();
        perms.set_mode(0o644);
        std::fs::set_permissions(&spec_path, perms).unwrap();
    }

    // Test Case 4: Write failure
    let unreadable_dir = root.join("readonly");
    std::fs::create_dir_all(&unreadable_dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&unreadable_dir).unwrap().permissions();
        perms.set_mode(0o555); // Read and execute only
        std::fs::set_permissions(&unreadable_dir, perms).unwrap();

        let res4 =
            crate::registry::specification::write_specification(&unreadable_dir, "S1", "content");
        assert!(res4.is_err());
        // create_dir_all might fail first, or write might fail

        // Cleanup
        let mut perms = std::fs::metadata(&unreadable_dir).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&unreadable_dir, perms).unwrap();
    }
}

#[test]
fn test_blueprint_io_errors_exhaustive() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let reg_dir = root.join("forge/registry");
    std::fs::create_dir_all(&reg_dir).unwrap();

    let manifest = Manifest {
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    std::fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    // File missing case
    let res = crate::registry::blueprint::read_blueprint(root, "S1", "B1");
    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("Error reading blueprint doc")
    );

    // Write failure
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let readonly_root = temp.path().join("readonly_bp");
        std::fs::create_dir_all(&readonly_root).unwrap();
        let mut perms = std::fs::metadata(&readonly_root).unwrap().permissions();
        perms.set_mode(0o555);
        std::fs::set_permissions(&readonly_root, perms).unwrap();

        let res2 =
            crate::registry::blueprint::write_blueprint(&readonly_root, "S1", "B1", "content");
        assert!(res2.is_err());

        let mut perms = std::fs::metadata(&readonly_root).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&readonly_root, perms).unwrap();
    }
}

#[test]
fn test_blueprint_data_skips_non_md_and_dirs() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let tasks_dir = root.join("forge/registry/specifications/S1/blueprints/B1/tasks");
    std::fs::create_dir_all(&tasks_dir).unwrap();

    // Valid md task
    std::fs::write(tasks_dir.join("T1.md"), "# T1: Title").unwrap();
    // Non-md task
    std::fs::write(tasks_dir.join("T2.txt"), "{}").unwrap();
    // No extension
    std::fs::write(tasks_dir.join("T3"), "{}").unwrap();
    // A directory
    std::fs::create_dir(tasks_dir.join("T4.md")).unwrap();

    let bp = get_blueprint_data(root, "S1", "B1").unwrap();
    assert_eq!(bp.tasks.len(), 1);
    assert_eq!(bp.tasks[0], "T1");
}

#[test]
fn test_manifest_schema_compiles_and_validates_default() {
    let schema_json = load_schema("manifest");
    let validator = Validator::new(&schema_json).expect("Invalid JSON schema for manifest");

    let default_instance = Manifest {
        version: "0.0.0".to_string(),
        ..Default::default()
    };
    let instance_json = serde_json::to_value(default_instance).unwrap();

    if !validator.is_valid(&instance_json) {
        println!(
            "Instance: {}",
            serde_json::to_string_pretty(&instance_json).unwrap()
        );
        let error = validator.validate(&instance_json).unwrap_err();
        println!("Validation error: {error}");
        panic!("Validation failed");
    }
}

#[test]
fn test_pulse_schema_compiles_and_validates_default() {
    let schema_json = load_schema("pulse");
    let validator = Validator::new(&schema_json).expect("Invalid JSON schema for pulse");

    let default_instance = TaskPulse::default();
    let instance_json = serde_json::to_value(default_instance).unwrap();

    if !validator.is_valid(&instance_json) {
        println!(
            "Instance: {}",
            serde_json::to_string_pretty(&instance_json).unwrap()
        );
        let error = validator.validate(&instance_json).unwrap_err();
        println!("Validation error: {error}");
        panic!("Validation failed");
    }
}

#[test]
fn test_crisis_schema_compiles_and_validates_default() {
    let schema_json = load_schema("crisis");
    let validator = Validator::new(&schema_json).expect("Invalid JSON schema for crisis");

    let default_instance = Crisis {
        gid: "S0001-B001-T01".to_string(),
        status: TaskStatus::Stuck,
        title: "Sample Task".to_string(),
        ..Default::default()
    };

    let instance_json = serde_json::to_value(default_instance).unwrap();

    if !validator.is_valid(&instance_json) {
        println!(
            "Instance: {}",
            serde_json::to_string_pretty(&instance_json).unwrap()
        );
        let error = validator.validate(&instance_json).unwrap_err();
        println!("Validation error: {error}");
        panic!("Validation failed");
    }
}

#[test]
fn test_manifest_schema_rejects_extra_properties() {
    let schema_json = load_schema("manifest");
    let validator = Validator::new(&schema_json).expect("Invalid JSON schema for manifest");

    let mut instance_json = serde_json::to_value(Manifest::default()).unwrap();
    instance_json
        .as_object_mut()
        .unwrap()
        .insert("extra_field".to_string(), serde_json::json!("should fail"));

    if validator.is_valid(&instance_json) {
        panic!("Manifest schema should have rejected extra_field");
    }
}

#[test]
fn test_actual_registry_manifest_validates() {
    let path = project_root().join("forge/registry/manifest.json");
    let content = std::fs::read_to_string(&path).expect("Failed to read registry manifest");
    let instance_json: serde_json::Value =
        serde_json::from_str(&content).expect("Failed to parse registry manifest");

    // Use our SchemaValidator in lax mode for resilience against schema evolution
    let schema_dir = project_root().join("forge/assets/schemas");
    let validator = crate::validator::SchemaValidator::new(&schema_dir);

    if let Err(e) = validator.validate_lax("manifest", &instance_json) {
        println!("Validation error for actual manifest: {e}");
        panic!("Actual registry manifest is invalid against the schema (even in lax mode)");
    }
}

#[test]
fn test_all_pulses_validate() {
    let schema_json = load_schema("pulse");
    let validator = Validator::new(&schema_json).expect("Invalid JSON schema for pulse");

    let pulse_dir = project_root().join("forge/_runtime/tasks");
    if !pulse_dir.exists() {
        return;
    }

    let mut pulses_found = 0;
    for entry in walkdir::WalkDir::new(pulse_dir) {
        let entry = entry.unwrap();
        if entry.file_type().is_file()
            && entry.path().file_name().is_some_and(|n| n == "pulse.json")
        {
            pulses_found += 1;
            let content = std::fs::read_to_string(entry.path()).unwrap();
            let instance_json: serde_json::Value = serde_json::from_str(&content).unwrap();

            if !validator.is_valid(&instance_json) {
                let error = validator.validate(&instance_json).unwrap_err();
                println!("Validation error for pulse {:?}: {}", entry.path(), error);
                panic!("Pulse at {:?} is invalid against the schema", entry.path());
            }
        }
    }
    println!("Validated {pulses_found} pulses");
}

#[test]
fn test_blueprint_serialization() {
    let blueprint = Blueprint {
        id: "B001".to_string(),
        title: "Test Blueprint".to_string(),
        tasks: vec!["T01".to_string()],
    };

    let content = serde_json::to_string(&blueprint).unwrap();
    assert!(content.contains("\"id\""));
    // tasks is skip_serializing in Blueprint
    assert!(!content.contains("\"tasks\""));
}

#[test]
fn test_dynamic_task_discovery() {
    let sandbox = Sandbox::new();
    sandbox.init_git().unwrap();

    sandbox
        .write_file(
            "forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md",
            "# T01: Title",
        )
        .unwrap();
    sandbox
        .write_file(
            "forge/registry/specifications/S0001/blueprints/B001/tasks/T02.md",
            "# T02: Title",
        )
        .unwrap();
    sandbox
        .write_file(
            "forge/registry/specifications/S0001/blueprints/B001/tasks/not-a-task.txt",
            "{}",
        )
        .unwrap();

    let blueprint = get_blueprint_data(&sandbox.path(), "S0001", "B001").unwrap();

    assert!(blueprint.tasks.contains(&"T01".to_string()));
    assert!(blueprint.tasks.contains(&"T02".to_string()));
    assert_eq!(blueprint.tasks.len(), 2);
}

#[test]
fn test_read_manifest_success() {
    let mut file = NamedTempFile::new().unwrap();
    let content = r#"{
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [
            {
                "id": "S0001",
                "title": "Test Spec",
                "blueprints": [
                    { "id": "B001", "title": "Foundation" }
                ]
            }
        ]
    }"#;
    file.write_all(content.as_bytes()).unwrap();

    let manifest = read_manifest(file.path(), None).unwrap();
    assert_eq!(manifest.project, "Forge");
    assert_eq!(manifest.specifications.len(), 1);
    assert_eq!(manifest.specifications[0].id, "S0001");
    assert_eq!(manifest.specifications[0].blueprints[0].id, "B001");
}

#[test]
fn test_task_from_markdown_extra_metadata() {
    let content = r#"<!-- FORGE_METADATA: {"id": "T1", "blueprint": "B1", "specification": "S1", "unknown_key": "value"} -->
# T1: Title
"#;
    let task = Task::from_markdown(content).unwrap();
    assert_eq!(task.id, "T1");
    assert_eq!(
        task.extra.get("unknown_key").unwrap().as_str().unwrap(),
        "value"
    );
}

#[test]
fn test_read_task_success() {
    let sandbox = Sandbox::new();
    sandbox.init_git().unwrap();
    let root = sandbox.path();

    let tasks_dir = root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    std::fs::create_dir_all(&tasks_dir).unwrap();
    let file_path = tasks_dir.join("T01.md");
    let content = "# T01: Test Task\n\n## 1. EARS REQUIREMENTS\n- The system shall work.\n\n## 2. BDD SCENARIOS\n- GIVEN a user WHEN they act THEN it works.";
    std::fs::write(&file_path, content).unwrap();

    // Setup manifest for metadata (T09)
    let reg_dir = root.join("forge/registry");
    std::fs::create_dir_all(&reg_dir).unwrap();
    let manifest = Manifest {
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                tasks: vec![TaskEntry {
                    id: "T01".to_string(),
                    blocks: vec!["T02".to_string()],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    sandbox
        .write_file(
            "forge/registry/manifest.json",
            serde_json::to_string(&manifest).unwrap(),
        )
        .unwrap();

    let task = read_task(&file_path).unwrap();
    assert_eq!(task.id, "T01");
    assert_eq!(task.blueprint, "B001");
    assert_eq!(task.specification, "S0001");
    assert_eq!(task.blocks, vec!["T02"]);
}

#[test]
fn test_specification_io() {
    let sandbox = Sandbox::new();
    sandbox.init_git().unwrap();
    let root = sandbox.path();

    let spec_id = "S0001";
    let content = "# Spec Content";

    // 1. Write spec
    write_specification(&root, spec_id, content).unwrap();

    // 2. Setup manifest to include the spec
    let manifest = Manifest {
        specifications: vec![SpecificationEntry {
            id: spec_id.to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };
    sandbox
        .write_file(
            "forge/registry/manifest.json",
            serde_json::to_string(&manifest).unwrap(),
        )
        .unwrap();

    // 3. Read spec success
    let read_back = read_specification(&root, spec_id, None).unwrap();
    assert_eq!(read_back, content);

    // 4. Read missing spec from manifest
    let res = read_specification(&root, "S9999", None);
    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("not found in manifest")
    );

    // 5. Read spec found in manifest but missing on disk
    let manifest2 = Manifest {
        specifications: vec![SpecificationEntry {
            id: "S2".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };
    sandbox
        .write_file(
            "forge/registry/manifest.json",
            serde_json::to_string(&manifest2).unwrap(),
        )
        .unwrap();
    let res2 = read_specification(&root, "S2", None);
    assert!(res2.is_err());
    assert!(res2.unwrap_err().to_string().contains("not found at"));
}

#[test]
fn test_blueprint_io() {
    let sandbox = Sandbox::new();
    sandbox.init_git().unwrap();
    let root = sandbox.path();

    let spec_id = "S0001";
    let bp_id = "B001";
    let content = "# Blueprint Content";

    // 1. Write blueprint
    write_blueprint(&root, spec_id, bp_id, content).unwrap();

    // 2. Read blueprint success
    let read_back = read_blueprint(&root, spec_id, bp_id).unwrap();
    assert_eq!(read_back, content);

    // 3. Read missing blueprint
    let res = read_blueprint(&root, spec_id, "B999");
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("Error reading"));

    // 4. get_blueprint_data when no tasks dir
    let data = get_blueprint_data(&root, spec_id, bp_id).unwrap();
    assert_eq!(data.id, bp_id);
    assert!(data.tasks.is_empty());
}

#[test]
fn test_read_registry_edge_cases() {
    let sandbox = Sandbox::new();
    sandbox.init_git().unwrap();
    let root = sandbox.path();

    // 1. Extension fallback (no .json exist, use original)
    let path = root.join("test.txt");
    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        specification: "S1".to_string(),
        title: "T".to_string(),
        ..Default::default()
    };
    let task_json = serde_json::json!({
        "id": task.id,
        "blueprint": task.blueprint,
        "specification": task.specification,
        "title": task.title,
        "depends_on": [],
        "blocks": [],
        "ears_requirements": ["Requirement 1"]
    });
    fs::write(&path, serde_json::to_string(&task_json).unwrap()).unwrap();
    let res: Task = read_registry(&path).unwrap();
    assert_eq!(res.id, "T1");

    // 2. Invalid JSON
    fs::write(&path, "invalid").unwrap();
    let res2: anyhow::Result<Task> = read_registry(&path);
    assert!(res2.is_err());

    // 3. Missing file
    let res3: anyhow::Result<Task> = read_registry(&root.join("missing"));
    assert!(res3.is_err());
}

#[test]
fn test_manifest_serialization_removes_status() {
    let sandbox = Sandbox::new();
    sandbox.init_git().unwrap();
    let root = sandbox.path();
    let manifest_path = root.join("forge/registry/manifest.json");

    // Create a manifest JSON with status fields (simulating old version)
    let old_manifest_json = serde_json::json!({
        "project": "Test",
        "version": "0.1.0",
        "specifications": [
            {
                "id": "S1",
                "title": "S1",
                "status": "APPROVED",
                "blueprints": [
                    {
                        "id": "B1",
                        "title": "B1",
                        "status": "APPROVED",
                        "tasks": [
                            {
                                "id": "T1",
                                "title": "T1",
                                "status": "IN_PROGRESS"
                            }
                        ]
                    }
                ]
            }
        ]
    });
    sandbox
        .write_file(
            "forge/registry/manifest.json",
            serde_json::to_string(&old_manifest_json).unwrap(),
        )
        .unwrap();

    // Create the task file so it can be 'found' by populate_computed_statuses (as Pending)
    sandbox
        .write_file(
            "forge/registry/specifications/S1/blueprints/B1/tasks/T1.md",
            "# T1: T1",
        )
        .unwrap();

    // Read manifest
    let manifest = read_manifest(&manifest_path, None).unwrap();

    // Write manifest back
    write_manifest(&manifest_path, &manifest).unwrap();

    // Read raw JSON and verify status fields are gone
    let new_content = fs::read_to_string(&manifest_path).unwrap();
    let new_json: serde_json::Value = serde_json::from_str(&new_content).unwrap();

    let spec = &new_json["specifications"][0];
    assert!(
        spec.get("status").is_none(),
        "Specification status should be removed from disk"
    );

    let bp = &spec["blueprints"][0];
    assert!(
        bp.get("status").is_none(),
        "Blueprint status should be removed from disk"
    );

    // Task status SHOULD be preserved in manifest as durable authority (S0012)
    let task = &bp["tasks"][0];
    assert!(
        task.get("status").is_some(),
        "Task status should be preserved in manifest"
    );
}

#[test]
fn test_get_validator_for_path() {
    let sandbox = Sandbox::new();
    sandbox.init_git().unwrap();
    let root = sandbox.path();

    sandbox.create_dir("forge").unwrap();

    let validator = utils::get_validator_for_path(&root).unwrap();
    assert_eq!(validator.schema_dir(), root.join("forge/assets/schemas"));
}

#[tokio::test]
async fn test_registry_interaction_uses_tempdir_and_sets_forge_root() {
    let _guard = crate::test_utils::SERIAL_TEST.lock().await.unwrap();
    let sandbox = Sandbox::new();

    // Verify that the workspace manager resolves the correct forge root via thread-local override
    let resolved_root = crate::workspace::WorkspaceManager::find_forge_root();
    assert_eq!(resolved_root, sandbox.path());
    assert!(resolved_root.exists());
}

mod when_committing_the_manifest {
    use super::*;
    use std::process::Command;

    fn configure_identity(root: &std::path::Path) {
        for args in [
            ["config", "user.email", "t@e.com"],
            ["config", "user.name", "t"],
        ] {
            Command::new("git")
                .arg("-C")
                .arg(root)
                .args(args)
                .output()
                .unwrap();
        }
    }

    fn subject_of_head(root: &std::path::Path) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["log", "-1", "--pretty=%s"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn files_in_head(root: &std::path::Path) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["show", "--name-only", "--pretty=format:", "HEAD"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    #[tokio::test]
    async fn should_commit_only_the_manifest_when_archived_pulse_is_gitignored() {
        let _guard = crate::test_utils::SERIAL_TEST.lock().await.unwrap();
        let sandbox = Sandbox::new();
        sandbox.init_git().unwrap();
        let root = sandbox.path();
        configure_identity(&root);

        let global_id = "S0001-B001-T01";

        sandbox
            .write_file(".gitignore", "forge/_runtime/\n")
            .unwrap();
        sandbox
            .write_file(
                "forge/registry/manifest.json",
                r#"{"project":"Test","version":"1.0.0","specifications":[]}"#,
            )
            .unwrap();
        sandbox
            .write_file(
                format!("forge/_runtime/archives/{global_id}/pulse.json"),
                r#"{"schema_version":1}"#,
            )
            .unwrap();

        let manifest_path = root.join("forge/registry/manifest.json");
        commit_manifest(&manifest_path, global_id, TaskStatus::Completed).unwrap();

        assert_eq!(
            subject_of_head(&root),
            format!(
                "merge({}): transition to {}",
                global_id,
                TaskStatus::Completed
            )
        );

        let files = files_in_head(&root);
        assert!(
            files.contains("forge/registry/manifest.json"),
            "manifest missing from commit: {files}"
        );
        assert!(
            !files.contains("pulse.json"),
            "archived pulse should not be committed: {files}"
        );
        assert!(
            !files.contains("forge/_runtime/archives"),
            "archived dir should not be committed: {files}"
        );
    }

    #[tokio::test]
    async fn should_commit_the_manifest_alone_when_no_pulse_was_archived() {
        let _guard = crate::test_utils::SERIAL_TEST.lock().await.unwrap();
        let sandbox = Sandbox::new();
        sandbox.init_git().unwrap();
        let root = sandbox.path();
        configure_identity(&root);

        sandbox
            .write_file(
                "forge/registry/manifest.json",
                r#"{"project":"Test","version":"1.0.0","specifications":[]}"#,
            )
            .unwrap();

        let manifest_path = root.join("forge/registry/manifest.json");
        commit_manifest(&manifest_path, "S0002-B001-T01", TaskStatus::Completed).unwrap();

        let files = files_in_head(&root);
        assert!(files.contains("forge/registry/manifest.json"), "{}", files);
        assert!(!files.contains("pulse.json"), "{}", files);
    }
}

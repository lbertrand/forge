use crate::pure::task_machine::TaskStatus;
use crate::registry::{Crisis, Manifest, Task, TaskPulse};
use jsonschema::Validator;
use std::path::PathBuf;

fn project_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn load_schema(name: &str) -> serde_json::Value {
    let path = project_root().join(format!("forge/assets/schemas/{}.json", name));
    let content = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("Failed to read schema file: {:?}", path));
    serde_json::from_str(&content)
        .unwrap_or_else(|_| panic!("Failed to parse JSON in schema: {:?}", path))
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
        println!("Validation error: {}", error);
        panic!("Validation failed");
    }
}

#[test]
fn test_task_schema_compiles_and_validates_default() {
    let schema_json = load_schema("task");
    let validator = Validator::new(&schema_json).expect("Invalid JSON schema for task");

    let default_instance = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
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
        println!("Validation error: {}", error);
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
        println!("Validation error: {}", error);
        panic!("Validation failed");
    }
}

#[test]
fn test_crisis_schema_compiles_and_validates_default() {
    let schema_json = load_schema("crisis");
    let validator = Validator::new(&schema_json).expect("Invalid JSON schema for crisis");

    let default_instance = Crisis {
        global_id: "S0001-B001-T01".to_string(),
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
        println!("Validation error: {}", error);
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
        println!("Validation error for actual manifest: {}", e);
        panic!("Actual registry manifest is invalid against the schema (even in lax mode)");
    }
}

#[test]
fn test_all_tasks_validate() {
    let schema_json = load_schema("task");
    let validator = Validator::new(&schema_json).expect("Invalid JSON schema for task");

    let spec_dir = project_root().join("forge/registry/specifications");
    let mut tasks_found = 0;

    for entry in walkdir::WalkDir::new(&spec_dir) {
        let entry = entry.unwrap();
        if entry.file_type().is_file()
            && entry.path().extension().is_some_and(|e| e == "json")
            && entry
                .path()
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with('T')
        {
            tasks_found += 1;
            let content = std::fs::read_to_string(entry.path()).unwrap();
            let instance_json: serde_json::Value = serde_json::from_str(&content).unwrap();

            if !validator.is_valid(&instance_json) {
                let error = validator.validate(&instance_json).unwrap_err();
                println!("Validation error for task {:?}: {}", entry.path(), error);
                panic!("Task at {:?} is invalid against the schema", entry.path());
            }
        }
    }
    assert!(tasks_found > 0, "No tasks were found to validate");
}

#[test]
fn test_all_pulses_validate() {
    let schema_json = load_schema("pulse");
    let validator = Validator::new(&schema_json).expect("Invalid JSON schema for pulse");

    let pulse_dir = project_root().join("forge/.runtime/pulses");
    if !pulse_dir.exists() {
        return;
    }

    let mut pulses_found = 0;
    for entry in std::fs::read_dir(pulse_dir).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_file()
            && entry.path().extension().is_some_and(|e| e == "json")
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
    println!("Validated {} pulses", pulses_found);
}

use std::path::PathBuf;
use jsonschema::Validator;
use crate::registry::{Manifest, Task, TaskPulse};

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
    
    let default_instance = Manifest::default();
    let instance_json = serde_json::to_value(default_instance).unwrap();
    
    if !validator.is_valid(&instance_json) {
        println!("Instance: {}", serde_json::to_string_pretty(&instance_json).unwrap());
        let error = validator.validate(&instance_json).unwrap_err();
        println!("Validation error: {}", error);
        panic!("Validation failed");
    }
}

#[test]
fn test_task_schema_compiles_and_validates_default() {
    let schema_json = load_schema("task");
    let validator = Validator::new(&schema_json).expect("Invalid JSON schema for task");
    
    let mut default_instance = Task::default();
    default_instance.id = "T01".to_string();
    default_instance.blueprint = "B001".to_string();
    default_instance.specification = "S0001".to_string();
    default_instance.title = "Sample Task".to_string();
    
    let instance_json = serde_json::to_value(default_instance).unwrap();
    
    if !validator.is_valid(&instance_json) {
        println!("Instance: {}", serde_json::to_string_pretty(&instance_json).unwrap());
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
        println!("Instance: {}", serde_json::to_string_pretty(&instance_json).unwrap());
        let error = validator.validate(&instance_json).unwrap_err();
        println!("Validation error: {}", error);
        panic!("Validation failed");
    }
}

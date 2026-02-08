use serde::{Deserialize, Serialize};
use std::path::Path;
use anyhow::Result;

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct SpecificationEntry {
    pub id: String,
    pub title: String,
    pub file: String,
    pub status: String,
    pub blueprint: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Manifest {
    pub project: String,
    pub version: String,
    pub status: String,
    pub specifications: Vec<SpecificationEntry>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Task {
    pub id: String,
    pub blueprint: String,
    pub title: String,
    pub status: String,
    pub depends_on: Vec<String>,
    pub blocks: Vec<String>,
    pub ears_requirements: Vec<String>,
}

pub fn read_manifest(path: &Path) -> Result<Manifest> {
    let content = std::fs::read_to_string(path)?;
    let manifest: Manifest = serde_json::from_str(&content)?;
    Ok(manifest)
}

pub fn read_task(path: &Path) -> Result<Task> {
    let content = std::fs::read_to_string(path)?;
    let task: Task = serde_json::from_str(&content)?;
    Ok(task)
}

pub fn write_manifest(path: &Path, manifest: &Manifest) -> Result<()> {
    let content = serde_json::to_string_pretty(manifest)?;
    std::fs::write(path, content)?;
    Ok(())
}

pub fn write_task(path: &Path, task: &Task) -> Result<()> {
    let content = serde_json::to_string_pretty(task)?;
    std::fs::write(path, content)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_read_manifest_success() {
        let mut file = NamedTempFile::new().unwrap();
        let content = r#"{
            "project": "Forge",
            "version": "0.1.0",
            "status": "IMPLEMENTATION",
            "specifications": [
                {
                    "id": "S0001",
                    "title": "Test Spec",
                    "file": "forge/specifications/S0001.md",
                    "status": "APPROVED",
                    "blueprint": "B0001"
                }
            ]
        }"#;
        file.write_all(content.as_bytes()).unwrap();

        let manifest = read_manifest(file.path()).unwrap();
        assert_eq!(manifest.project, "Forge");
        assert_eq!(manifest.specifications.len(), 1);
        assert_eq!(manifest.specifications[0].id, "S0001");
    }

    #[test]
    fn test_read_task_success() {
        let mut file = NamedTempFile::new().unwrap();
        let content = r#"{
            "id": "B0001-T01",
            "blueprint": "B0001",
            "title": "Test Task",
            "status": "PENDING",
            "depends_on": [],
            "blocks": ["B0001-T02"],
            "ears_requirements": ["The system shall work."]
        }"#;
        file.write_all(content.as_bytes()).unwrap();

        let task = read_task(file.path()).unwrap();
        assert_eq!(task.id, "B0001-T01");
        assert_eq!(task.blueprint, "B0001");
        assert_eq!(task.status, "PENDING");
        assert_eq!(task.blocks, vec!["B0001-T02"]);
    }

    #[test]
    fn test_read_manifest_invalid_json() {
        let mut file = NamedTempFile::new().unwrap();
        let content = r#"{ "project": "Forge", "invalid": true }"#;
        file.write_all(content.as_bytes()).unwrap();

        let result = read_manifest(file.path());
        assert!(result.is_err());
    }

    #[test]
    fn test_read_task_invalid_json() {
        let mut file = NamedTempFile::new().unwrap();
        let content = r#"{ "id": "B0001-T01", "invalid": true }"#;
        file.write_all(content.as_bytes()).unwrap();

        let result = read_task(file.path());
        assert!(result.is_err());
    }

    #[test]
    fn test_write_manifest_success() {
        let file = NamedTempFile::new().unwrap();
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            status: "IMPLEMENTATION".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0001".to_string(),
                title: "Test Spec".to_string(),
                file: "forge/specifications/S0001.md".to_string(),
                status: "APPROVED".to_string(),
                blueprint: Some("B0001".to_string()),
            }],
        };

        write_manifest(file.path(), &manifest).unwrap();

        let read_back = read_manifest(file.path()).unwrap();
        assert_eq!(manifest, read_back);
    }

    #[test]
    fn test_write_task_success() {
        let file = NamedTempFile::new().unwrap();
        let task = Task {
            id: "B0001-T01".to_string(),
            blueprint: "B0001".to_string(),
            title: "Test Task".to_string(),
            status: "PENDING".to_string(),
            depends_on: vec![],
            blocks: vec!["B0001-T02".to_string()],
            ears_requirements: vec!["The system shall work.".to_string()],
        };

        write_task(file.path(), &task).unwrap();

        let read_back = read_task(file.path()).unwrap();
        assert_eq!(task, read_back);
    }
}

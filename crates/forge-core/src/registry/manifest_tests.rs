#[cfg(test)]
mod tests {
    use crate::pure::task_machine::TaskStatus;
    use crate::registry::manifest::{
        BlueprintEntry, Manifest, SpecificationEntry, TaskEntry, read_manifest, write_manifest,
    };
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_manifest_status_computed_status_distinction() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let manifest_path = root.join("forge/registry/manifest.json");
        fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();

        let task = TaskEntry {
            id: "T1".to_string(),
            status: TaskStatus::Ready, // Ledger status
            ..Default::default()
        };

        let bp = BlueprintEntry {
            id: "B1".to_string(),
            tasks: vec![task],
            ..Default::default()
        };

        let spec = SpecificationEntry {
            id: "S1".to_string(),
            blueprints: vec![bp],
            ..Default::default()
        };

        let manifest = Manifest {
            project: "test".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![spec],
            ..Default::default()
        };

        write_manifest(&manifest_path, &manifest).unwrap();

        // Now simulate a pulse state that differs from the manifest
        let task_dir = root.join("forge/registry/specifications/S1/blueprints/B1/tasks");
        fs::create_dir_all(&task_dir).unwrap();
        let task_file = task_dir.join("T1.md");
        fs::write(&task_file, "# T1\n").unwrap();

        // Setup pulse with InProgress status
        let pulse_dir = root.join("forge/_runtime/tasks/S1-B1-T1");
        fs::create_dir_all(&pulse_dir).unwrap();
        let pulse_path = pulse_dir.join("pulse.json");
        fs::write(
            &pulse_path,
            r#"{"context": {"status": "IN_PROGRESS", "phase": "IMPLEMENTATION"}}"#,
        )
        .unwrap();

        // Read manifest - it should NOT overwrite task.status with computed_status
        let loaded = read_manifest(&manifest_path).unwrap();
        let loaded_task = &loaded.specifications[0].blueprints[0].tasks[0];

        assert_eq!(
            loaded_task.status,
            TaskStatus::Ready,
            "Manifest Ledger status should be preserved"
        );
        assert_eq!(
            loaded_task.computed_status,
            TaskStatus::InProgress,
            "Pulse Reality status should be identified"
        );
    }

    #[test]
    fn test_read_manifest_migration_tracing() {
        use crate::registry::manifest::read_manifest_with_tracing;
        use crate::registry::pulse::TaskPulse;

        let temp = tempdir().unwrap();
        let root = temp.path();
        let manifest_path = root.join("forge/registry/manifest.json");
        fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();

        // Write a V0 manifest
        let v0_manifest = serde_json::json!({
            "project": "test",
            "version": "0.1.0",
            "schema_version": 0,
            "specifications": []
        });
        fs::write(&manifest_path, serde_json::to_string(&v0_manifest).unwrap()).unwrap();

        let gid = "S1-B1-T1";

        // Call read_manifest_with_tracing
        let _ = read_manifest_with_tracing(&manifest_path, Some(gid)).unwrap();

        // Verify finding was recorded
        let findings = TaskPulse::read_findings(root, gid).unwrap();
        assert!(!findings.is_empty(), "Findings log should not be empty");
        let migration_finding = findings
            .iter()
            .find(|f| f.details.contains("Migrated manifest.json from V0 to V1"));
        assert!(
            migration_finding.is_some(),
            "Migration finding should be present"
        );
    }
}

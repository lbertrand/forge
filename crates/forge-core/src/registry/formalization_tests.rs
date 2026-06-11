#[cfg(test)]
mod formalization_tests {
    use crate::registry::manifest::Manifest;
    use crate::registry::pulse::{TaskPulse, FindingLogEntry};
    use crate::registry::crisis::Crisis;
    use crate::registry::migration::CURRENT_SCHEMA_VERSION;
    use serde_json::json;

    #[test]
    fn test_durable_structs_default_schema_version() {
        assert_eq!(Manifest::default().schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(TaskPulse::default().schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(FindingLogEntry::default().schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(Crisis::default().schema_version, CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn test_serialization_includes_schema_version() {
        let structs: Vec<serde_json::Value> = vec![
            serde_json::to_value(Manifest::default()).unwrap(),
            serde_json::to_value(TaskPulse::default()).unwrap(),
            serde_json::to_value(FindingLogEntry::default()).unwrap(),
            serde_json::to_value(Crisis::default()).unwrap(),
        ];

        for json in structs {
            assert_eq!(json["schema_version"], CURRENT_SCHEMA_VERSION);
        }
    }

    #[test]
    fn test_deserialization_populates_default_schema_version() {
        // Test FindingLogEntry specifically as it's often used in JSONL
        let json = json!({
            "ts": 123456789,
            "agent": "SMITH",
            "type": "VERDICT",
            "details": "Test"
        });
        let entry: FindingLogEntry = serde_json::from_value(json).unwrap();
        assert_eq!(entry.schema_version, CURRENT_SCHEMA_VERSION);

        // Test Crisis
        let json = json!({
            "gid": "S1-B1-T1",
            "status": "STUCK",
            "failure_count": 0,
            "title": "Test",
            "dependency_analysis": {
                "depends_on": [],
                "blocks": []
            },
            "error_history": []
        });
        let crisis: Crisis = serde_json::from_value(json).unwrap();
        assert_eq!(crisis.schema_version, CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn test_pulse_read_archive_no_side_effects() {
        use tempfile::tempdir;
        use std::fs;
        use crate::registry::pulse::TaskPulse;

        let root = tempdir().unwrap();
        let archive_dir = root.path().join("forge/archives/S1-B1-T1");
        fs::create_dir_all(&archive_dir).unwrap();

        // Create a V0 pulse in archive (no schema_version)
        let v0_pulse = serde_json::json!({
            "context": {
                "status": "COMPLETED"
            }
        });
        fs::write(
            archive_dir.join("pulse.json"),
            serde_json::to_string(&v0_pulse).unwrap()
        ).unwrap();

        // Ensure runtime dir does NOT exist
        let runtime_dir = root.path().join("forge/_runtime/tasks/S1-B1-T1");
        assert!(!runtime_dir.exists());

        // Read the pulse
        let pulse = TaskPulse::read(root.path(), "S1-B1-T1").unwrap();

        // Verify it was migrated in memory
        assert_eq!(pulse.schema_version, CURRENT_SCHEMA_VERSION);

        // Verify NO runtime directory was created
        assert!(!runtime_dir.exists(), "Runtime directory should NOT be created when reading from archive");
    }
}

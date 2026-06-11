#[cfg(test)]
mod formalization_tests {
    use crate::registry::manifest::Manifest;
    use crate::registry::pulse::{TaskPulse, FindingLogEntry};
    use crate::registry::crisis::Crisis;
    use crate::registry::migration::CURRENT_SCHEMA_VERSION;
    use serde_json::json;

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

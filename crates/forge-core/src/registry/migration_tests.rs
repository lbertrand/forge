#[cfg(test)]
mod migration_integration_tests {
    use crate::registry::manifest::read_manifest;
    use crate::registry::migration::CURRENT_SCHEMA_VERSION;
    use crate::registry::pulse::TaskPulse;
    use serde_json::json;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_manifest_lazy_migration() {
        let temp = tempdir().unwrap();
        let manifest_path = temp.path().join("manifest.json");

        // GIVEN a manifest without schema_version (Version 0)
        let legacy_manifest = json!({
            "project": "Test",
            "version": "0.1.0",
            "vision": { "status": "APPROVED" },
            "config": {
                "gates": {},
                "modularity": { "max_file_lines": 500, "max_test_file_lines": 6000 }
            },
            "specifications": []
        });
        fs::write(
            &manifest_path,
            serde_json::to_string(&legacy_manifest).unwrap(),
        )
        .unwrap();

        // WHEN we read it
        let manifest = read_manifest(&manifest_path, None).unwrap();

        // THEN it SHALL be migrated to the CURRENT_SCHEMA_VERSION
        // Note: If CURRENT_SCHEMA_VERSION > 0, this will fail if migration isn't implemented.
        assert_eq!(manifest.schema_version, CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn test_pulse_lazy_migration() {
        let temp = tempdir().unwrap();
        let global_id = "S0001-B001-T01";
        let pulse_dir = temp.path().join("forge/_runtime/tasks").join(global_id);
        fs::create_dir_all(&pulse_dir).unwrap();
        let pulse_path = pulse_dir.join("pulse.json");

        // GIVEN a pulse without schema_version (Version 0)
        let legacy_pulse = json!({
            "context": {
                "phase": "IDLE",
                "failure_count": 0,
                "rework_count": 0
            }
        });
        fs::write(&pulse_path, serde_json::to_string(&legacy_pulse).unwrap()).unwrap();

        // WHEN we read it
        let pulse = TaskPulse::read(temp.path(), global_id).unwrap();

        // THEN it SHALL be migrated to the CURRENT_SCHEMA_VERSION
        assert_eq!(pulse.schema_version, CURRENT_SCHEMA_VERSION);
    }
}

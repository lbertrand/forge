#[cfg(test)]
mod tests {
    use crate::pure::migration::CURRENT_SCHEMA_VERSION;
    use crate::registry::crisis::Crisis;
    use crate::registry::manifest::Manifest;
    use crate::registry::pulse::{FindingLogEntry, TaskPulse};
    use serde_json::json;
    use std::fs;
    use tempfile::tempdir;

    mod when_managing_registry_schemas {
        use super::*;

        #[test]
        fn should_assign_current_schema_version_to_durable_structs_by_default() {
            assert_eq!(Manifest::default().schema_version, CURRENT_SCHEMA_VERSION);
            assert_eq!(TaskPulse::default().schema_version, CURRENT_SCHEMA_VERSION);
            assert_eq!(
                FindingLogEntry::default().schema_version,
                CURRENT_SCHEMA_VERSION
            );
            assert_eq!(Crisis::default().schema_version, CURRENT_SCHEMA_VERSION);
        }

        #[test]
        fn should_include_schema_version_field_when_serializing_durable_structs() {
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
        fn should_populate_default_schema_version_during_deserialization_if_missing() {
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
        fn should_read_from_archives_without_creating_unnecessary_runtime_directories() {
            let root = tempdir().unwrap();
            let archive_dir = root.path().join("forge/_runtime/archives/S1-B1-T1");
            fs::create_dir_all(&archive_dir).unwrap();

            // Create a V0 pulse in archive (no schema_version)
            let v0_pulse = json!({
                "context": {
                    "status": "COMPLETED"
                }
            });
            fs::write(
                archive_dir.join("pulse.json"),
                serde_json::to_string(&v0_pulse).unwrap(),
            )
            .unwrap();

            // Ensure runtime dir does NOT exist
            let runtime_dir = root.path().join("forge/_runtime/tasks/S1-B1-T1");
            assert!(!runtime_dir.exists());

            // Read the pulse
            let pulse = TaskPulse::read(root.path(), "S1-B1-T1").unwrap();

            // Verify it was migrated in memory
            assert_eq!(pulse.schema_version, CURRENT_SCHEMA_VERSION);

            // Verify NO runtime directory was created
            assert!(
                !runtime_dir.exists(),
                "Runtime directory should NOT be created when reading from archive"
            );
        }

        #[test]
        fn should_automatically_populate_and_overwrite_schema_version_during_file_write_operations()
        {
            use crate::registry::crisis::{Crisis, write_crisis};
            use crate::registry::manifest::{Manifest, write_manifest};
            use crate::registry::pulse::{FindingLogEntry, FindingType, TaskPulse};

            let temp = tempdir().unwrap();
            let root = temp.path();

            // 1. Verify Manifest write auto-populates schema_version
            let manifest_path = root.join("manifest.json");
            let manifest = Manifest {
                project: "TestProject".to_string(),
                schema_version: 99, // Set dummy version
                ..Default::default()
            };

            write_manifest(&manifest_path, &manifest).unwrap();

            // Read raw file to verify written schema_version
            let written_manifest_json: serde_json::Value =
                serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
            assert_eq!(
                written_manifest_json["schema_version"],
                CURRENT_SCHEMA_VERSION
            );

            // 2. Verify TaskPulse write auto-populates schema_version
            let gid = "S0001-B001-T01";
            let pulse = TaskPulse {
                schema_version: 99, // Set dummy version
                ..Default::default()
            };

            pulse.write(root, gid).unwrap();

            let pulse_path = root
                .join("forge/_runtime/tasks")
                .join(gid)
                .join("pulse.json");
            let written_pulse_json: serde_json::Value =
                serde_json::from_str(&fs::read_to_string(&pulse_path).unwrap()).unwrap();
            assert_eq!(written_pulse_json["schema_version"], CURRENT_SCHEMA_VERSION);

            // 3. Verify Crisis write auto-populates schema_version
            let crisis = Crisis {
                gid: gid.to_string(),
                schema_version: 99, // Set dummy version
                ..Default::default()
            };

            write_crisis(root, &crisis).unwrap();

            let crisis_path = root
                .join("forge/_runtime/tasks")
                .join(gid)
                .join("crisis.json");
            let written_crisis_json: serde_json::Value =
                serde_json::from_str(&fs::read_to_string(&crisis_path).unwrap()).unwrap();
            assert_eq!(
                written_crisis_json["schema_version"],
                CURRENT_SCHEMA_VERSION
            );

            // 4. Verify FindingLogEntry append auto-populates schema_version
            let entry = FindingLogEntry {
                timestamp_secs: 12345,
                schema_version: 99, // Dummy version
                agent: "TEST_AGENT".to_string(),
                entry_type: FindingType::Checkpoint,
                details: "Finding log test".to_string(),
                ..Default::default()
            };

            TaskPulse::append_finding(root, gid, entry).unwrap();

            let findings_log_path = root
                .join("forge/_runtime/tasks")
                .join(gid)
                .join("findings.log");
            let log_content = fs::read_to_string(&findings_log_path).unwrap();
            let log_entry: serde_json::Value = serde_json::from_str(log_content.trim()).unwrap();
            assert_eq!(log_entry["schema_version"], CURRENT_SCHEMA_VERSION);
        }
    }
}

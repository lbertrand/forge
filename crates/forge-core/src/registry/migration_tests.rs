#[cfg(test)]
mod migration_integration_tests {
    use crate::registry::manifest::read_manifest;
    use crate::registry::migration::CURRENT_SCHEMA_VERSION;
    use crate::registry::pulse::TaskPulse;
    use serde_json::json;
    use std::fs;
    use tempfile::tempdir;

    mod when_executing_lazy_schema_migrations {
        use super::*;

        #[test]
        fn should_migrate_legacy_manifest_to_current_version_upon_read() {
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
            assert_eq!(manifest.schema_version, CURRENT_SCHEMA_VERSION);
        }

        #[test]
        fn should_migrate_legacy_pulse_to_current_version_upon_read() {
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

        #[test]
        fn should_preserve_unknown_fields_during_manifest_read_and_write() {
            use crate::registry::manifest::{read_manifest, write_manifest};
            let temp = tempdir().unwrap();
            let root = temp.path();
            let manifest_path = root.join("forge/registry/manifest.json");
            fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();

            // Write a manifest with unknown fields at multiple levels
            let original_json = json!({
                "project": "test",
                "version": "0.1.0",
                "schema_version": 1,
                "future_field": "preserved",
                "config": {
                    "gates": {},
                    "modularity": {
                        "max_file_lines": 500,
                        "max_test_file_lines": 6000
                    },
                    "unknown_config_field": 42
                },
                "specifications": [
                    {
                        "id": "S1",
                        "title": "Spec 1",
                        "unknown_spec_field": true,
                        "blueprints": [
                            {
                                "id": "B1",
                                "title": "BP 1",
                                "unknown_bp_field": "BP",
                                "tasks": [
                                    {
                                        "id": "T1",
                                        "title": "Task 1",
                                        "unknown_task_field": [1, 2, 3]
                                    }
                                ]
                            }
                        ]
                    }
                ]
            });

            fs::write(
                &manifest_path,
                serde_json::to_string_pretty(&original_json).unwrap(),
            )
            .unwrap();

            // Read and write back
            let manifest = read_manifest(&manifest_path, None).unwrap();
            write_manifest(&manifest_path, &manifest).unwrap();

            // Verify preservation
            let saved_content = fs::read_to_string(&manifest_path).unwrap();
            let saved_json: serde_json::Value = serde_json::from_str(&saved_content).unwrap();

            assert_eq!(saved_json["future_field"], "preserved");
            assert_eq!(saved_json["config"]["unknown_config_field"], 42);
            assert_eq!(saved_json["specifications"][0]["unknown_spec_field"], true);
            assert_eq!(
                saved_json["specifications"][0]["blueprints"][0]["unknown_bp_field"],
                "BP"
            );
            assert_eq!(
                saved_json["specifications"][0]["blueprints"][0]["tasks"][0]["unknown_task_field"],
                json!([1, 2, 3])
            );
        }

        #[test]
        fn should_halt_finding_read_when_migration_failure_occurs() {
            let temp = tempdir().unwrap();
            let root = temp.path();
            let gid = "S1-B1-T1";
            let pulse_dir = root.join("forge/_runtime/tasks").join(gid);
            fs::create_dir_all(&pulse_dir).unwrap();
            let log_path = pulse_dir.join("findings.log");

            // Write finding with future version to trigger migration failure
            let future_finding = json!({
                "ts": 100,
                "schema_version": 999,
                "agent": "SYSTEM",
                "type": "VERDICT",
                "details": "Future finding"
            });
            fs::write(
                &log_path,
                serde_json::to_string(&future_finding).unwrap() + "\n",
            )
            .unwrap();

            let result = TaskPulse::read_findings(root, gid);
            assert!(result.is_err());
            assert!(
                result
                    .unwrap_err()
                    .to_string()
                    .contains("Unsupported future state")
            );
        }

        #[test]
        fn should_migrate_legacy_crisis_to_current_version_upon_read() {
            use crate::registry::crisis::read_crisis;
            let temp = tempdir().unwrap();
            let gid = "S0001-B001-T01";
            let task_dir = temp.path().join("forge/_runtime/tasks").join(gid);
            fs::create_dir_all(&task_dir).unwrap();
            let crisis_path = task_dir.join("crisis.json");

            // GIVEN a crisis without schema_version (Version 0)
            let legacy_crisis = json!({
                "gid": gid,
                "status": "STUCK",
                "failure_count": 1,
                "title": "Test",
                "dependency_analysis": {},
                "error_history": []
            });
            fs::write(&crisis_path, serde_json::to_string(&legacy_crisis).unwrap()).unwrap();

            // WHEN we read it
            let crisis = read_crisis(temp.path(), gid).unwrap();

            // THEN it SHALL be migrated to the CURRENT_SCHEMA_VERSION
            assert_eq!(crisis.schema_version, CURRENT_SCHEMA_VERSION);
        }

        #[test]
        fn should_initialize_crisis_with_current_schema_version_by_default() {
            use crate::registry::crisis::Crisis;
            let crisis = Crisis::default();
            assert_eq!(crisis.schema_version, CURRENT_SCHEMA_VERSION);
        }
    }
}

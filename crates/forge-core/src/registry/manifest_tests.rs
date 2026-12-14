#[cfg(test)]
mod tests {
    use crate::pure::task_machine::TaskStatus;
    use crate::registry::manifest::{
        BlueprintEntry, Manifest, SpecificationEntry, TaskEntry, read_manifest, write_manifest,
    };
    use std::fs;
    use tempfile::tempdir;

    mod when_reading_manifest {
        use super::*;

        #[test]
        fn should_distinguish_ledger_status_from_pulse_reality_status() {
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
            let loaded = read_manifest(&manifest_path, None).unwrap();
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

        mod with_schema_migration_tracing {
            use super::*;
            use crate::registry::pulse::TaskPulse;

            #[test]
            fn should_record_migration_finding_when_global_id_is_provided() {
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

                // Call read_manifest with tracing
                let _ = read_manifest(&manifest_path, Some(gid)).unwrap();

                // Verify finding was recorded
                let findings = TaskPulse::read_findings(root, gid).unwrap();
                let migration_finding_exists = findings
                    .iter()
                    .any(|f| f.details.contains("Migrated manifest.json from V0 to V1"));
                assert!(
                    migration_finding_exists,
                    "Migration finding should be present in findings: {findings:?}"
                );
            }

            #[tokio::test]
            async fn should_record_migration_finding_when_global_id_is_in_environment() {
                use crate::test_utils::SERIAL_TEST;
                let _guard = SERIAL_TEST.lock().await.unwrap();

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

                // Call read_manifest with explicit active task ID
                let _ = read_manifest(&manifest_path, Some(gid)).unwrap();

                // Verify finding was recorded
                let findings = TaskPulse::read_findings(root, gid).unwrap();
                let migration_finding_exists = findings
                    .iter()
                    .any(|f| f.details.contains("Migrated manifest.json from V0 to V1"));
                assert!(
                    migration_finding_exists,
                    "Migration finding should be present via active task ID"
                );
            }

            #[tokio::test]
            async fn should_skip_migration_finding_when_no_context_is_available() {
                use crate::test_utils::SERIAL_TEST;
                let _guard = SERIAL_TEST.lock().await.unwrap();
                let old_env = std::env::var("FORGE_GLOBAL_ID").ok();
                unsafe {
                    std::env::remove_var("FORGE_GLOBAL_ID");
                }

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

                // Call read_manifest without context
                let _ = read_manifest(&manifest_path, None).unwrap();

                // Verify NO finding was recorded (we check if any directory was created under _runtime/tasks)
                let tasks_dir = root.join("forge/_runtime/tasks");
                if tasks_dir.exists() {
                    let entries = std::fs::read_dir(tasks_dir).unwrap();
                    assert_eq!(entries.count(), 0, "No task findings should be recorded");
                }

                if let Some(val) = old_env {
                    unsafe {
                        std::env::set_var("FORGE_GLOBAL_ID", val);
                    }
                }
            }

            #[test]
            fn should_ignore_and_strip_effective_status_when_saving_manifest() {
                let temp = tempdir().unwrap();
                let root = temp.path();
                let manifest_path = root.join("forge/registry/manifest.json");
                fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();

                // Write a manifest containing legacy/runtime effective_status
                let json_content = serde_json::json!({
                    "project": "test",
                    "version": "0.1.0",
                    "schema_version": 1,
                    "specifications": [
                        {
                            "id": "S1",
                            "title": "Spec 1",
                            "effective_status": "VERIFIED",
                            "blueprints": [
                                {
                                    "id": "B1",
                                    "title": "Blueprint 1",
                                    "effective_status": "VERIFIED",
                                    "tasks": [
                                        {
                                            "id": "T1",
                                            "title": "Task 1",
                                            "status": "READY",
                                            "effective_status": "VERIFIED"
                                        }
                                    ]
                                }
                            ]
                        }
                    ]
                });
                fs::write(
                    &manifest_path,
                    serde_json::to_string_pretty(&json_content).unwrap(),
                )
                .unwrap();

                let tx = crate::transaction::AtomicTransaction::new(&manifest_path);
                let res = tx.execute(|m: &mut Manifest| {
                    m.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Review;
                    Ok(())
                });

                assert!(
                    res.is_ok(),
                    "Manifest transaction should succeed: {:?}",
                    res.err()
                );

                // Verify the saved JSON on disk does NOT contain effective_status
                let saved_content = fs::read_to_string(&manifest_path).unwrap();
                assert!(
                    !saved_content.contains("effective_status"),
                    "effective_status should be stripped from manifest: {saved_content}"
                );
            }
        }
    }

    mod when_resolving_archive_retention {
        use crate::registry::manifest::{
            DEFAULT_ARCHIVE_RETENTION_DAYS, FacilityConfig, RetentionPolicy,
        };

        #[test]
        fn should_default_to_30_days_when_retention_is_none() {
            let config = FacilityConfig::default();
            assert_eq!(
                config.effective_archive_retention_days(),
                DEFAULT_ARCHIVE_RETENTION_DAYS
            );
            assert_eq!(config.effective_archive_retention_days(), 30);
        }

        #[test]
        fn should_respect_configured_retention_days_including_zero() {
            let zero_config = FacilityConfig {
                retention: Some(RetentionPolicy {
                    archive_retention_days: 0,
                }),
                ..Default::default()
            };
            assert_eq!(zero_config.effective_archive_retention_days(), 0);

            let custom_config = FacilityConfig {
                retention: Some(RetentionPolicy {
                    archive_retention_days: 7,
                }),
                ..Default::default()
            };
            assert_eq!(custom_config.effective_archive_retention_days(), 7);
        }
    }
}

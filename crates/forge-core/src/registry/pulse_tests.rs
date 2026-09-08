use super::*;
use crate::pure::task_machine::TaskStatus;
use tempfile::tempdir;

#[cfg(test)]
mod tests {
    use super::*;

    mod when_handling_task_pulse {
        use super::*;

        #[test]
        fn should_deserialize_pulse_with_lax_validation_preserving_unknown_fields() {
            let json = serde_json::json!({
                "context": {
                    "current_phase": "IMPLEMENTATION",
                    "failure_count": 0,
                    "unknown_field": "preserved"
                },
                "root_unknown": 123
            });

            let pulse: TaskPulse = serde_json::from_value(json).unwrap();

            // Verify unknown fields are in 'extra' maps
            assert_eq!(
                pulse.extra.get("root_unknown").unwrap(),
                &serde_json::json!(123)
            );
            assert_eq!(
                pulse
                    .context
                    .as_ref()
                    .unwrap()
                    .extra
                    .get("unknown_field")
                    .unwrap(),
                &serde_json::json!("preserved")
            );

            // Verify roundtrip preserves them
            let roundtrip = serde_json::to_value(&pulse).unwrap();
            assert_eq!(roundtrip["root_unknown"], 123);
            assert_eq!(roundtrip["context"]["unknown_field"], "preserved");
        }

        #[test]
        fn should_reject_status_modification_patches_to_prevent_bypassing_state_machine() {
            let temp = tempdir().unwrap();
            let global_id = "S0001-B001-T01";

            let mut pulse = TaskPulse::default();
            let ctx = PulseContext {
                status: Some(TaskStatus::InProgress),
                ..Default::default()
            };
            pulse.context = Some(ctx);

            pulse.write(temp.path(), global_id).unwrap();

            // Attempt to bypass state machine via patch_pulse
            let patch = serde_json::json!([
                { "op": "replace", "path": "/context/extra/status", "value": "COMPLETED" }
            ]);
            let res = TaskPulse::write_patch(temp.path(), global_id, patch, None);

            let error_message = res.unwrap_err().to_string();
            assert!(
                error_message.contains("ACCESS_DENIED"),
                "Expected ACCESS_DENIED error, got: {error_message}"
            );
        }

        #[test]
        fn should_not_allow_terminal_status_transitions_via_pulse_patch_merge() {
            let mut base = TaskPulse::default();
            let ctx_base = PulseContext {
                status: Some(TaskStatus::InProgress),
                ..Default::default()
            };
            base.context = Some(ctx_base);

            let mut other = TaskPulse::default();
            let ctx_other = PulseContext {
                status: Some(TaskStatus::Completed),
                ..Default::default()
            };
            other.context = Some(ctx_other);

            base.patch(other);

            // Status should NOT have changed because terminal transitions are blocked in patch
            let status = base.context.unwrap().status.unwrap();
            assert_eq!(status, TaskStatus::InProgress);
        }

        #[test]
        fn should_migrate_and_read_legacy_findings_with_current_schema_version() {
            let temp = tempdir().unwrap();
            let root = temp.path();
            let gid = "S1-B1-T1";
            let task_dir = root.join("forge/_runtime/tasks").join(gid);
            std::fs::create_dir_all(&task_dir).unwrap();

            // Write a legacy entry (no schema_version)
            let legacy_entry = serde_json::json!({
                "ts": 123456789,
                "agent": "SMITH",
                "type": "VERDICT",
                "verdict": "PASS",
                "details": "Legacy finding"
            });
            let log_path = task_dir.join("findings.log");
            std::fs::write(&log_path, format!("{legacy_entry}\n")).unwrap();

            let findings = TaskPulse::read_findings(root, gid).unwrap();
            assert_eq!(findings.len(), 1);
            assert_eq!(findings[0].details, "Legacy finding");
            assert_eq!(
                findings[0].schema_version,
                crate::pure::migration::CURRENT_SCHEMA_VERSION
            );
        }

        #[test]
        fn should_successfully_apply_stringified_patch_operations() {
            let temp = tempdir().unwrap();
            let gid = "S0001-B001-T01";

            let pulse = TaskPulse::default();
            pulse.write(temp.path(), gid).unwrap();

            // LLMs sometimes stringify elements in an array:
            let patch = serde_json::json!([
                r#"{"op": "add", "path": "/context/current_step", "value": "TDD_START"}"#
            ]);
            TaskPulse::write_patch(temp.path(), gid, patch, None).unwrap();

            let reloaded = TaskPulse::read(temp.path(), gid).unwrap();
            assert_eq!(
                reloaded.context.unwrap().extra.get("current_step").unwrap(),
                &serde_json::json!("TDD_START")
            );
        }
    }
}

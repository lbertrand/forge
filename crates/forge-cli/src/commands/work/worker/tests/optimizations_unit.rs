use crate::commands::work::worker::TaskPulsePaths;
use crate::commands::work::worker::errors::analyze_failure_patterns;
use crate::commands::work::worker::ready::pre_flight_oracle;
use forge_core::registry::pulse::{FindingLogEntry, FindingType, PulseContext};
use forge_core::registry::{PulsePhase, TaskPulse};
use std::collections::BTreeMap;
use tempfile::tempdir;

mod when_checking_oracle_freshness {
    use super::*;

    #[tokio::test]
    async fn should_fail_pre_flight_when_artifact_is_stale() {
        let temp_dir = tempdir().unwrap();
        let repository_path = temp_dir.path().to_path_buf();

        // Setup git repo for hygiene check (even though we're testing freshness, Foreman role triggers it)
        crate::commands::work::worker::tests::setup_git_repo(&repository_path);
        let workspace_path = repository_path.join("ws");
        std::fs::create_dir_all(&workspace_path).unwrap();

        let global_id = "S0001-B001-T01";
        let start_timestamp = 1000;

        // Setup pulse with implementation start TS
        let mut pulse = TaskPulse::default();
        let context = PulseContext {
            phase: PulsePhase::Inspection,
            implementation_start_ts: Some(start_timestamp),
            ..Default::default()
        };
        pulse.context = Some(context);
        pulse.write(&repository_path, global_id).unwrap();

        let paths = TaskPulsePaths {
            cwd: &repository_path,
            task_id: "T01",
            global_id,
            task_path: &repository_path.join("task.md"),
            workspace_path: &workspace_path,
        };

        let (sender, _receiver) = tokio::sync::mpsc::unbounded_channel();

        // Stale artifact (Older than start_timestamp)
        TaskPulse::append_finding(
            &repository_path,
            global_id,
            FindingLogEntry {
                timestamp_secs: 500,
                schema_version: 1,
                agent: "SMITH".to_string(),
                verdict: Some("PASS".to_string()),
                details: "Old stuff".to_string(),
                entry_type: FindingType::Verdict,
                finding_class: None,
                extra: BTreeMap::new(),
                data: None,
            },
        )
        .unwrap();

        let oracle_result = pre_flight_oracle(&pulse, &paths, &sender).await.unwrap();
        assert!(oracle_result.is_some());
        assert!(oracle_result.unwrap().contains("RE-66 violation"));
    }

    #[tokio::test]
    async fn should_pass_pre_flight_when_fresh_artifact_exists() {
        let temp_dir = tempdir().unwrap();
        let repository_path = temp_dir.path().to_path_buf();

        // Setup git repo for hygiene check (even though we're testing freshness, Foreman role triggers it)
        crate::commands::work::worker::tests::setup_git_repo(&repository_path);
        let workspace_path = repository_path.join("ws");
        std::fs::create_dir_all(&workspace_path).unwrap();

        let global_id = "S0001-B001-T01";
        let start_timestamp = 1000;

        // Setup pulse with implementation start TS
        let mut pulse = TaskPulse::default();
        let context = PulseContext {
            phase: PulsePhase::Inspection,
            implementation_start_ts: Some(start_timestamp),
            ..Default::default()
        };
        pulse.context = Some(context);
        pulse.write(&repository_path, global_id).unwrap();

        let paths = TaskPulsePaths {
            cwd: &repository_path,
            task_id: "T01",
            global_id,
            task_path: &repository_path.join("task.md"),
            workspace_path: &workspace_path,
        };

        let (sender, _receiver) = tokio::sync::mpsc::unbounded_channel();

        // Fresh artifact (Newer than start_timestamp)
        TaskPulse::append_finding(
            &repository_path,
            global_id,
            FindingLogEntry {
                timestamp_secs: 1500,
                schema_version: 1,
                agent: "SMITH".to_string(),
                verdict: Some("PASS".to_string()),
                details: "New stuff".to_string(),
                entry_type: FindingType::Verdict,
                finding_class: None,
                extra: BTreeMap::new(),
                data: None,
            },
        )
        .unwrap();

        let oracle_result = pre_flight_oracle(&pulse, &paths, &sender).await.unwrap();
        assert!(
            oracle_result.is_none(),
            "Oracle should pass when fresh artifact exists"
        );
    }
}

mod when_analyzing_failure_patterns {
    use super::*;

    #[test]
    fn should_provide_rework_hint_containing_agent_details_and_verdict() {
        let temp_dir = tempdir().unwrap();
        let repository_path = temp_dir.path().to_path_buf();
        let global_id = "S0001-B001-T01";

        // Setup findings with a failure
        TaskPulse::append_finding(
            &repository_path,
            global_id,
            FindingLogEntry {
                timestamp_secs: 100,
                schema_version: 1,
                agent: "AUDITOR".to_string(),
                verdict: Some("REWORK".to_string()),
                details: "Coverage too low (85%)".to_string(),
                entry_type: FindingType::Verdict,
                finding_class: None,
                extra: BTreeMap::new(),
                data: None,
            },
        )
        .unwrap();

        let failure_hint = analyze_failure_patterns(&repository_path, global_id).unwrap();
        assert!(failure_hint.is_some());
        let failure_hint_text = failure_hint.unwrap();
        assert!(failure_hint_text.contains("CRITICAL REWORK DIRECTIVE"));
        assert!(failure_hint_text.contains("AUDITOR"));
        assert!(failure_hint_text.contains("Coverage too low (85%)"));
    }
}

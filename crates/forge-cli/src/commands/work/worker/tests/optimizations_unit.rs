use crate::commands::work::worker::TaskPulsePaths;
use crate::commands::work::worker::errors::analyze_failure_patterns;
use crate::commands::work::worker::ready::pre_flight_oracle;
use forge_core::registry::pulse::{FindingLogEntry, FindingType, PulseContext};
use forge_core::registry::{PulsePhase, TaskPulse};
use std::collections::BTreeMap;
use tempfile::tempdir;

#[tokio::test]
async fn test_oracle_freshness_check() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // Setup git repo for hygiene check (even though we're testing freshness, Foreman role triggers it)
    crate::commands::work::worker::tests::setup_git_repo(&path);
    let ws_path = path.join("ws");
    std::fs::create_dir_all(&ws_path).unwrap();

    let global_id = "S0001-B001-T01";
    let start_ts = 1000;

    // 1. Setup pulse with implementation start TS
    let mut pulse = TaskPulse::default();
    let context = PulseContext {
        phase: PulsePhase::Inspection,
        implementation_start_ts: Some(start_ts),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, global_id).unwrap();

    let paths = TaskPulsePaths {
        cwd: &path,
        task_id: "T01",
        global_id,
        task_path: &path.join("task.md"),
        workspace_path: &ws_path,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();

    // CASE A: Stale artifact (Older than start_ts)
    TaskPulse::append_finding(
        &path,
        global_id,
        FindingLogEntry {
            timestamp_secs: 500,
            schema_version: 1,
            agent: "SMITH".to_string(),
            verdict: Some("PASS".to_string()),
            details: "Old stuff".to_string(),
            entry_type: FindingType::Verdict,
            extra: BTreeMap::new(),
            data: None,
        },
    )
    .unwrap();

    let result = pre_flight_oracle(&pulse, &paths, &tx).await.unwrap();
    assert!(result.is_some());
    assert!(result.unwrap().contains("RE-66 violation"));

    // CASE B: Fresh artifact (Newer than start_ts)
    TaskPulse::append_finding(
        &path,
        global_id,
        FindingLogEntry {
            timestamp_secs: 1500,
            schema_version: 1,
            agent: "SMITH".to_string(),
            verdict: Some("PASS".to_string()),
            details: "New stuff".to_string(),
            entry_type: FindingType::Verdict,
            extra: BTreeMap::new(),
            data: None,
        },
    )
    .unwrap();

    let result = pre_flight_oracle(&pulse, &paths, &tx).await.unwrap();
    assert!(
        result.is_none(),
        "Oracle should pass when fresh artifact exists"
    );
}

#[test]
fn test_analyze_failure_patterns_hint() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    let global_id = "S0001-B001-T01";

    // Setup findings with a failure
    TaskPulse::append_finding(
        &path,
        global_id,
        FindingLogEntry {
            timestamp_secs: 100,
            schema_version: 1,
            agent: "AUDITOR".to_string(),
            verdict: Some("REWORK".to_string()),
            details: "Coverage too low (85%)".to_string(),
            entry_type: FindingType::Verdict,
            extra: BTreeMap::new(),
            data: None,
        },
    )
    .unwrap();

    let hint = analyze_failure_patterns(&path, global_id).unwrap();
    assert!(hint.is_some());
    let hint_text = hint.unwrap();
    assert!(hint_text.contains("CRITICAL REWORK DIRECTIVE"));
    assert!(hint_text.contains("AUDITOR"));
    assert!(hint_text.contains("Coverage too low (85%)"));
}

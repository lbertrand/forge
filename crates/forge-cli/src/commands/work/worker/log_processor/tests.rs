use super::detectors;
use super::findings;
use super::noise;
use super::*;
use std::fs;
use tempfile::tempdir;

#[test]
fn test_clean_line() {
    assert_eq!(clean_line(""), "");
    assert_eq!(
        clean_line("I0605 21:10:18.368523 25743 log.go:398] Real message"),
        "Real message"
    );
    assert_eq!(
        clean_line("E0605 21:10:18.368523 25743 log.go:398] Error message"),
        "Error message"
    );
    assert_eq!(clean_line("Not a glog line"), "Not a glog line");
    assert_eq!(clean_line("I1234 but no bracket"), "I1234 but no bracket");
}

#[test]
fn test_quota_filter() {
    let mut suppressing = false;
    let mut critical = None;
    let mut last = None;
    let mut ctx = LogContext {
        agent_tag: "TEST",
        global_id: "S1",
        suppressing_error: &mut suppressing,
        critical_error: &mut critical,
        last_line: &mut last,
        is_critical: false,
    };

    assert!(detectors::quota_filter(
        &mut ctx,
        "TerminalQuotaError: exhausted"
    ));
    assert!(*ctx.suppressing_error);
    assert_eq!(
        ctx.critical_error.as_deref(),
        Some("TerminalQuotaError: exhausted")
    );
}

#[test]
fn test_error_dump_filter() {
    let mut suppressing = true;
    let mut critical = None;
    let mut last = None;
    let mut ctx = LogContext {
        agent_tag: "TEST",
        global_id: "S1",
        suppressing_error: &mut suppressing,
        critical_error: &mut critical,
        last_line: &mut last,
        is_critical: false,
    };

    assert!(detectors::error_dump_filter(&mut ctx, "}", "}"));
    assert!(detectors::error_dump_filter(&mut ctx, "some", "  indented"));
    assert!(*ctx.suppressing_error);

    assert!(!detectors::error_dump_filter(
        &mut ctx,
        "Normal line",
        "Normal line"
    ));
    assert!(!*ctx.suppressing_error);
}

#[test]
fn test_noise_filter() {
    let mut suppressing = false;
    let mut critical = None;
    let mut last = None;
    let mut ctx = LogContext {
        agent_tag: "TEST",
        global_id: "S1",
        suppressing_error: &mut suppressing,
        critical_error: &mut critical,
        last_line: &mut last,
        is_critical: false,
    };

    assert!(noise::noise_filter(&mut ctx, "cached credentials"));
    assert!(noise::noise_filter(&mut ctx, "YOLO MODE"));
    assert!(!noise::noise_filter(&mut ctx, "Important message"));

    // Critical error suppression test
    ctx.is_critical = true;
    assert!(!noise::noise_filter(&mut ctx, "error getting token source"));
    assert!(!noise::noise_filter(&mut ctx, "failed to get oauth token"));
}

#[test]
fn test_critical_error_detector() {
    let mut suppressing = false;
    let mut critical = None;
    let mut last = None;
    let mut ctx = LogContext {
        agent_tag: "TEST",
        global_id: "S1",
        suppressing_error: &mut suppressing,
        critical_error: &mut critical,
        last_line: &mut last,
        is_critical: false,
    };

    detectors::critical_error_detector(&mut ctx, "quota exceeded");
    assert!(ctx.is_critical);
    assert_eq!(critical.as_deref(), Some("quota exceeded"));
}

#[test]
fn test_infrastructure_noise_filter() {
    let mut suppressing = false;
    let mut critical = None;
    let mut last = None;
    let mut ctx = LogContext {
        agent_tag: "TEST",
        global_id: "S1",
        suppressing_error: &mut suppressing,
        critical_error: &mut critical,
        last_line: &mut last,
        is_critical: false,
    };

    assert!(noise::infrastructure_noise_filter(&mut ctx, "trace: 0x123"));
    ctx.is_critical = true;
    assert!(!noise::infrastructure_noise_filter(
        &mut ctx,
        "trace: 0x123"
    ));
}

#[test]
fn test_verbose_runtime_noise_filter() {
    let mut suppressing = false;
    let mut critical = None;
    let mut last = None;
    let mut ctx = LogContext {
        agent_tag: "TEST",
        global_id: "S1",
        suppressing_error: &mut suppressing,
        critical_error: &mut critical,
        last_line: &mut last,
        is_critical: false,
    };

    assert!(noise::verbose_runtime_noise_filter(
        &mut ctx,
        "jsonrpc request"
    ));
    assert!(noise::verbose_runtime_noise_filter(&mut ctx, "● tool"));
    assert!(noise::verbose_runtime_noise_filter(
        &mut ctx,
        "I0605 21:10:18.368523 25743 log.go:398] msg"
    ));
}

#[test]
fn test_json_finding_filter() {
    let mut suppressing = false;
    let mut critical = None;
    let mut last = None;
    let mut ctx = LogContext {
        agent_tag: "TEST",
        global_id: "S1",
        suppressing_error: &mut suppressing,
        critical_error: &mut critical,
        last_line: &mut last,
        is_critical: false,
    };

    let json = r#"{"type":"VERDICT","agent":"SMITH","verdict":"PASS","details":"All good"}"#;
    assert!(findings::json_finding_filter(&mut ctx, json));
    assert!(!findings::json_finding_filter(&mut ctx, "not json"));
}

#[test]
fn test_pulse_noise_filter() {
    let mut suppressing = false;
    let mut critical = None;
    let mut last = None;
    let mut ctx = LogContext {
        agent_tag: "TEST",
        global_id: "S1",
        suppressing_error: &mut suppressing,
        critical_error: &mut critical,
        last_line: &mut last,
        is_critical: false,
    };

    assert!(noise::pulse_noise_filter(&mut ctx, "pulse COMPLETED"));
    assert!(noise::pulse_noise_filter(&mut ctx, "some_fn()"));
}

#[test]
fn test_mcp_error_filter() {
    let mut suppressing = false;
    let mut critical = None;
    let mut last = None;
    let mut ctx = LogContext {
        agent_tag: "TEST",
        global_id: "S1",
        suppressing_error: &mut suppressing,
        critical_error: &mut critical,
        last_line: &mut last,
        is_critical: false,
    };

    assert!(!detectors::mcp_error_filter(&mut ctx, "mcp error occurred"));
}

#[test]
fn test_write_to_log_file_truncation() {
    let temp = tempdir().unwrap();
    let log_path = temp.path().join("test.log");
    let mut f = fs::File::create(&log_path).unwrap();

    let long_line = "a".repeat(30_000);
    write_to_log_file(&mut f, &long_line);

    let content = fs::read_to_string(&log_path).unwrap();
    assert!(content.contains("[TRUNCATED"));
    assert!(content.len() < 3000);
}

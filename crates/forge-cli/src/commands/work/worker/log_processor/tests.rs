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
#[test]
fn test_critical_error_detector_ignores_retries() {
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

    // Should ignore retry lines
    detectors::critical_error_detector(
        &mut ctx,
        "Attempt 1 failed with status 429. Retrying with backoff...",
    );
    assert!(!ctx.is_critical);
    assert!(ctx.critical_error.is_none());

    // Should still catch real terminal errors
    detectors::critical_error_detector(&mut ctx, "status: 429");
    assert!(ctx.is_critical);
    assert_eq!(ctx.critical_error.as_deref(), Some("status: 429"));
}

#[test]
fn test_critical_error_detector_ignores_transient_auth() {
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

    // Should ignore transient auth with recovery intent
    detectors::critical_error_detector(&mut ctx, "Failed to get OAuth token... trying silent auth");
    assert!(!ctx.is_critical);
    assert!(ctx.critical_error.is_none());

    // Should still catch terminal auth errors
    detectors::critical_error_detector(&mut ctx, "Failed to get OAuth token: permission denied");
    assert!(ctx.is_critical);
    assert!(ctx.critical_error.is_some());
}

#[test]
fn test_success_detector_clears_error() {
    let mut suppressing = false;
    let mut critical = Some("status: 429".to_string());
    let mut last = None;
    let mut ctx = LogContext {
        agent_tag: "TEST",
        global_id: "S1",
        suppressing_error: &mut suppressing,
        critical_error: &mut critical,
        last_line: &mut last,
        is_critical: true,
    };

    // Detection of success should clear the critical error
    detectors::success_detector(&mut ctx, "I have successfully completed Task T01");
    assert!(ctx.critical_error.is_none());

    // Should handle Auditor pattern
    *ctx.critical_error = Some("status: 429".to_string());
    detectors::success_detector(
        &mut ctx,
        "The industrial compliance audit has been successfully completed.",
    );
    assert!(ctx.critical_error.is_none());

    // Should handle PASS verdict pattern
    *ctx.critical_error = Some("status: 429".to_string());
    detectors::success_detector(
        &mut ctx,
        "The pulse state has been updated with a PASS verdict",
    );
    assert!(ctx.critical_error.is_none());
}

#[test]
fn test_success_detector_json_verdict() {
    let mut suppressing = false;
    let mut critical = Some("quota exceeded".to_string());
    let mut last = None;
    let mut ctx = LogContext {
        agent_tag: "TEST",
        global_id: "S1",
        suppressing_error: &mut suppressing,
        critical_error: &mut critical,
        last_line: &mut last,
        is_critical: true,
    };

    // Detection of JSON PASS verdict should clear the critical error
    detectors::success_detector(
        &mut ctx,
        r#"{"type":"VERDICT","agent":"SMITH","verdict":"PASS","details":"..."}"#,
    );
    assert!(ctx.critical_error.is_none());
}

#[test]
fn test_success_detector_new_patterns() {
    let mut suppressing = false;
    let mut critical = Some("failed to get oauth token".to_string());
    let mut last = None;
    let mut ctx = LogContext {
        agent_tag: "TEST",
        global_id: "S1",
        suppressing_error: &mut suppressing,
        critical_error: &mut critical,
        last_line: &mut last,
        is_critical: true,
    };

    // Should clear on "successfully implemented"
    detectors::success_detector(
        &mut ctx,
        "I have successfully implemented all requirements for task S0020-B001-T04.",
    );
    assert!(ctx.critical_error.is_none());

    // Should clear on "successfully transitioned"
    *ctx.critical_error = Some("failed to get oauth token".to_string());
    detectors::success_detector(
        &mut ctx,
        "The agent has successfully transitioned to the next phase.",
    );
    assert!(ctx.critical_error.is_none());

    // Should clear on "transitioned the task pulse phase"
    *ctx.critical_error = Some("failed to get oauth token".to_string());
    detectors::success_detector(
        &mut ctx,
        "* Transitioned the task pulse phase from IMPLEMENTATION to INSPECTION_PENDING.",
    );
    assert!(ctx.critical_error.is_none());
}

#[test]
fn test_integration_transient_recovery() {
    let mut suppressing = false;
    let mut critical = None;
    let mut last = None;

    let lines = vec![
        "Starting task...",
        "Attempt 1 failed with status 429. Retrying with backoff...",
        "status: 429", // This will set critical_error
        "Successfully retried!",
        "I have successfully completed Task T01", // This should clear it
    ];

    for line in lines {
        process_log_line(
            line,
            &mut None,
            "SMITH",
            "S0020-B001-T01",
            &mut suppressing,
            &mut critical,
            &mut last,
        );
    }

    assert!(
        critical.is_none(),
        "Critical error should have been cleared by success message"
    );
}

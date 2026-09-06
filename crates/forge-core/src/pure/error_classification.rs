/// Returns true if `code` appears in `msg` as a standalone token (not as part of a
/// larger alphanumeric run, e.g. matching "429" but not "1429" or "4290").
#[must_use]
pub fn contains_status_code(msg: &str, code: &str) -> bool {
    let mut start = 0;
    while let Some(idx) = msg[start..].find(code) {
        let abs_idx = start + idx;
        let pre_char = if abs_idx > 0 {
            msg.as_bytes().get(abs_idx - 1).copied()
        } else {
            None
        };
        let post_char = msg.as_bytes().get(abs_idx + code.len()).copied();

        let pre_is_alphanumeric = pre_char.is_some_and(|b| b.is_ascii_alphanumeric());
        let post_is_alphanumeric = post_char.is_some_and(|b| b.is_ascii_alphanumeric());

        if !pre_is_alphanumeric && !post_is_alphanumeric {
            // Guard against file:line patterns like "manager.go:429]" or "src/lib.rs:503:"
            if pre_char == Some(b':') && abs_idx > 1 {
                let text_before = &msg[..abs_idx - 1];
                let last_token = text_before
                    .rsplit(|c: char| c.is_whitespace() || c == '[' || c == '(' || c == '<')
                    .next()
                    .unwrap_or("");
                if last_token.contains('.')
                    || last_token.contains('/')
                    || post_char == Some(b']')
                    || post_char == Some(b':')
                {
                    start = abs_idx + 1;
                    continue;
                }
            }
            return true;
        }
        start = abs_idx + 1;
    }
    false
}

/// Fatal quota errors that should halt the swarm immediately (RE-45), but not penalize the task.
/// `message` is expected to already be lowercased.
#[must_use]
pub fn is_fatal_quota_error(message: &str) -> bool {
    message.contains("terminalquotaerror")
        || message.contains("quota_exhausted")
        || message.contains("quota exceeded")
        || message.contains("individual quota reached")
        || message.contains("resource exhausted")
        || message.contains("resource_exhausted")
}

/// Transient errors that should NOT increment failure_count.
/// These are infrastructure/quota issues, not implementation failures.
/// `message` is expected to already be lowercased.
#[must_use]
pub fn is_transient_error(message: &str) -> bool {
    message.contains("rate limit")
        || message.contains("quota")
        || contains_status_code(message, "429")
        || message.contains("gaxioserror")
        || message.contains("silence timeout")
        || message.contains("hard timed out")
        || message.contains("service unavailable")
        || contains_status_code(message, "503")
        || contains_status_code(message, "502")
        || message.contains("econnreset")
        || message.contains("connection reset by peer")
        || message.contains("not logged into antigravity")
        || message.contains("error getting token source")
        || message.contains("failed to get oauth token")
        || message.contains("network issue")
        || message.contains("network error")
        || message.contains("network timed out")
        || message.contains("failed to connect")
        || message.contains("connection refused")
        || message.contains("connection error")
        || message.contains("connection closed")
        || message.contains("timed out")
        || message.contains("timeout")
}

/// Evaluates whether a high rework count (>= 5) should trigger a hard DeadLetter cliff
/// or convert pure hardening nitpicks into recorded review debt.
#[must_use]
pub fn should_convert_rework_to_debt(findings: &[crate::registry::pulse::FindingLogEntry]) -> bool {
    use crate::registry::pulse::FindingClass;

    if findings.is_empty() {
        return false;
    }

    let has_plan_correctness = findings
        .iter()
        .any(|f| f.finding_class == Some(FindingClass::PlanCorrectness));

    if has_plan_correctness {
        return false; // Cannot convert functional correctness failures to debt
    }

    findings
        .iter()
        .any(|f| f.finding_class == Some(FindingClass::VerificationHardening))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_detect_status_code_as_standalone_token() {
        assert!(contains_status_code("http 429 too many requests", "429"));
        assert!(contains_status_code("error status: 429", "429"));
        assert!(contains_status_code("status:429", "429"));
        assert!(!contains_status_code("error 14290", "429"));
        assert!(!contains_status_code("error 1429", "429"));
        assert!(!contains_status_code(
            "conversation_manager.go:429] Starting new conversation",
            "429"
        ));
        assert!(!contains_status_code("src/lib.rs:503:10: error", "503"));
    }

    #[test]
    fn should_classify_fatal_quota_errors() {
        assert!(is_fatal_quota_error("terminalquotaerror: limit reached"));
        assert!(is_fatal_quota_error("quota_exhausted"));
        assert!(is_fatal_quota_error("resource exhausted"));
        assert!(!is_fatal_quota_error("some unrelated error"));
    }

    #[test]
    fn should_classify_transient_errors() {
        assert!(is_transient_error("rate limit exceeded"));
        assert!(is_transient_error("http 503 service unavailable"));
        assert!(is_transient_error("econnreset"));
        assert!(!is_transient_error("some unrelated error"));
    }

    #[test]
    fn should_evaluate_graduated_review_debt() {
        use crate::registry::pulse::{FindingClass, FindingLogEntry, FindingType};

        let hardening_entry = FindingLogEntry {
            entry_type: FindingType::Verdict,
            finding_class: Some(FindingClass::VerificationHardening),
            ..Default::default()
        };

        let correctness_entry = FindingLogEntry {
            entry_type: FindingType::Verdict,
            finding_class: Some(FindingClass::PlanCorrectness),
            ..Default::default()
        };

        assert!(should_convert_rework_to_debt(std::slice::from_ref(
            &hardening_entry
        )));
        assert!(!should_convert_rework_to_debt(&[
            hardening_entry,
            correctness_entry
        ]));
    }
}

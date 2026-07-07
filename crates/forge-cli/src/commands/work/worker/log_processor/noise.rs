use super::LogContext;

/// Filters common static noise patterns from the log stream.
pub fn noise_filter(context: &mut LogContext, cleaned_line: &str) -> bool {
    let lower = cleaned_line.to_lowercase();
    if lower.contains("failed to get oauth token")
        || lower.contains("error getting token source")
        || lower.contains("failed to make code assist backend request")
    {
        *context.suppressing_error = true;
    }

    if context.is_critical {
        return false;
    }

    static NOISE_PATTERNS: &[&str] = &[
        "yolo mode",
        "cached credentials",
        "automatically approved",
        "silent auth",
        "keyring",
        "telemetry propagation",
        "experiments refreshed",
        "oauth: authenticated",
        "backend project id",
        "permissiongrants",
        "synced active project",
        "print mode:",
        "sending message",
        "forwarding user message",
        "plannerresponse",
        "store manager shutting down",
        "stopping conversation stream",
        "language server shutting down",
        "node:internal",
        "task_queues",
        "cache(",
        "singleflight refresh failed",
        "failed to poll",
        "fetchadmincontrols",
        "starting language server",
        "language server will attempt to listen",
        "language server listening on",
        "entering local chrome mode",
        "creating trajectory store manager",
        "auth succeeded, refreshing",
        "state refresh took",
        "initialized server successfully",
        "last check was less than",
        "launching cli mode",
        "failed to resolve geminidir",
        "cli app data directory",
        "creating cli server backend",
        "project: discovered project",
        "project: failed to add project resource",
        "initializing cli store manager",
        "cli settings initialized",
        "cli store manager initialized",
        "applyauthresult:",
        "authprovider",
        "propagating selected model override",
        "auth done received",
        "starting experiment refresh",
        "reloading system slash commands",
        "starting new conversation",
        "creating new cascade trajectory",
        "conversation using project id",
        "created conversation",
        "getconversationdetail",
        "project: switching to conversation",
        "streaming conversation",
        "starting conversation update stream",
        "failed to set auth token",
        "error getting token source",
        "failed to get load code assist response",
        "failed to get oauth token",
        "drip stopped",
        "tool confirmation for conversation",
        "model output error:",
        "is not fully accessible (readable: true, writable: false), skipping update",
        "sending user message to conversation",
        "slash commands unchanged",
        "error executing cascade step:",
        "listexperiments",
        "fetchavailablemodels",
        "spawned background update process",
        "userinfo",
        "mcp issues detected",
        "failed to make code assist backend request",
        "ignoring invalid allow entry",
        "no shared config permissions",
        "quotarefreshloop: starting reload",
        "ignoring idle update because we are waiting for running",
    ];

    NOISE_PATTERNS.iter().any(|p| lower.contains(p))
}

/// Filters infrastructure-level noise unless a critical error is active.
pub fn infrastructure_noise_filter(context: &mut LogContext, cleaned_line: &str) -> bool {
    if context.is_critical {
        return false;
    }

    static INFRA_PATTERNS: &[&str] = &[
        ".go:",
        "server.go:",
        "v1internal:",
        "trace: 0x",
        "streamgeneratecontent",
        "auto-approving tool confirmation",
    ];

    let lower = cleaned_line.to_lowercase();
    INFRA_PATTERNS.iter().any(|p| lower.contains(p)) || cleaned_line.starts_with("at ")
}

/// Filters verbose runtime noise unless a critical error is active.
pub fn verbose_runtime_noise_filter(context: &mut LogContext, cleaned_line: &str) -> bool {
    if context.is_critical {
        return false;
    }

    static VERBOSE_PATTERNS: &[&str] = &["jsonrpc", "v1internal:", "trace: 0x", "executing tool"];

    let lower = cleaned_line.to_lowercase();
    if VERBOSE_PATTERNS.iter().any(|p| lower.contains(p)) {
        return true;
    }

    if cleaned_line.starts_with('●') {
        return true;
    }

    // Generic glog-style noise suppression
    if (cleaned_line.starts_with('I')
        || cleaned_line.starts_with('W')
        || cleaned_line.starts_with('E')
        || cleaned_line.starts_with('F'))
        && (cleaned_line.len() > 5
            && cleaned_line.as_bytes()[1..5]
                .iter()
                .all(|b| b.is_ascii_digit())
            && cleaned_line.as_bytes()[5] == b' ')
    {
        return true;
    }

    false
}

/// Filters internal pulse lifecycle markers.
pub fn pulse_noise_filter(_context: &mut LogContext, cleaned_line: &str) -> bool {
    if cleaned_line.contains("pulse FINISHED")
        || cleaned_line.contains("pulse COMPLETED")
        || cleaned_line.contains("pulse FAILED")
    {
        return true;
    }
    if cleaned_line.ends_with("()") && !cleaned_line.contains(' ') {
        return true;
    }
    false
}

/// Suppresses duplicate consecutive lines in the console.
pub fn deduplication_filter(context: &mut LogContext, cleaned_line: &str) -> bool {
    context.last_line.as_deref() == Some(cleaned_line)
}

pub mod approved;
pub mod error_helpers;
pub mod errors;
pub mod executor;
pub mod log_processor;
pub mod proposed;
pub mod ready;
pub mod ready_helpers;
pub mod review;
pub mod spawner;
pub mod stream_processor;

use std::path::Path;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum WorkerResult {
    Success,
    SoftFailure, // Triggered by gate violations (REWORK), allows incremental fix.
    UserDeclined,
    Shutdown,
    Blocked,
}

/// Propagates findings from log to pulse evidence (RE-10)
pub fn propagate_findings(
    pulse: &mut forge_core::registry::TaskPulse,
    findings: Vec<forge_core::registry::pulse::FindingLogEntry>,
) {
    let mut context = pulse.context.take().unwrap_or_default();
    let mut evidence = context
        .extra
        .remove("evidence")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();

    for finding in findings {
        if let Ok(val) = serde_json::to_value(finding)
            && !evidence.contains(&val)
        {
            evidence.push(val);
        }
    }

    context
        .extra
        .insert("evidence".to_string(), serde_json::Value::Array(evidence));
    pulse.context = Some(context);
}

#[derive(Clone, Copy)]
pub struct TaskPulsePaths<'a> {
    pub cwd: &'a Path,
    pub task_id: &'a str,
    pub global_id: &'a str,
    pub task_path: &'a Path,
    pub workspace_path: &'a Path,
}

#[cfg(test)]
pub mod tests;

pub use self::approved::process_approved_task;
pub use self::approved::process_approved_task_inner;
pub use self::errors::handle_task_error;
#[cfg(any(test, feature = "test-support"))]
pub use self::executor::MockExecutor;
pub use self::executor::{AgentExecutor, RealExecutor, SandboxedExecutor, SpawnConfig};
pub use self::log_processor::process_log_line;
pub use self::proposed::process_proposed_task_inner;
pub use self::ready::process_ready_task;
pub use self::ready::process_ready_task_inner;
pub use self::review::process_review_task;
pub use self::review::process_review_task_inner;
pub use self::spawner::spawn_agent;
pub use self::stream_processor::process_stream_line;

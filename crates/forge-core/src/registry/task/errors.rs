use crate::pure::task_machine::TaskStatus;
use std::path::PathBuf;

/// Why [`transition_task`](super::transitions::transition_task) refused a transition.
///
/// These are returned inside `anyhow::Error`, so nothing about the existing
/// signatures changes. A caller that needs to react to one specific rejection
/// downcasts instead of searching the message text:
///
/// ```ignore
/// if let Some(TransitionError::HygieneViolation { .. }) = err.downcast_ref() {
///     // handle the uncommitted-worktree case
/// }
/// ```
///
/// The `Display` output is byte-identical to the `anyhow!` strings these replaced.
/// Operators read these messages in logs, and several tests assert on them
/// exactly, so the wording is deliberately unchanged.
#[derive(Debug, thiserror::Error)]
pub enum TransitionError {
    /// The state machine does not allow this status pair.
    #[error("INVALID_TRANSITION")]
    NotAllowed,

    /// A task this one depends on has not reached a terminal status.
    #[error("INVALID_TRANSITION: Dependency {dependency} is not COMPLETED (current: {status})")]
    DependencyIncomplete {
        /// Task id of the incomplete dependency.
        dependency: String,
        /// The status that dependency is currently in.
        status: TaskStatus,
    },

    /// RE-56: the task's worktree still holds uncommitted changes, so it cannot
    /// be proposed to the Director or Integrator.
    #[error(
        "HYGIENE_VIOLATION: Cannot transition task {global_id} to PROPOSED. Worktree has uncommitted changes."
    )]
    HygieneViolation {
        /// Global id of the task whose worktree is dirty.
        global_id: String,
    },

    /// No task file exists at the given path.
    #[error("Task file not found at {path:?}")]
    TaskFileMissing {
        /// The path that was checked.
        path: PathBuf,
    },

    /// A transition was attempted without the required global id.
    #[error("global_id is required for transition_task")]
    MissingGlobalId,

    /// No forge root could be resolved from the task path.
    #[error("Could not find forge root for path {path:?}")]
    ForgeRootNotFound {
        /// The path the search started from.
        path: PathBuf,
    },
}

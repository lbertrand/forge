pub mod errors;
pub mod executor;
pub mod proposed;
pub mod ready;
pub mod review;
pub mod spawner;

use std::path::Path;

#[derive(Debug, PartialEq)]
pub enum WorkerResult {
    Success,
    UserDeclined,
    Shutdown,
}

#[derive(Clone, Copy)]
pub struct TaskPulsePaths<'a> {
    pub cwd: &'a Path,
    pub task_id: &'a str,
    pub global_id: &'a str,
    pub task_path: &'a Path,
    pub blueprint_path: Option<&'a Path>,
    pub specification_path: Option<&'a Path>,
    pub vision_path: Option<&'a Path>,
    pub workspace_path: &'a Path,
}

#[cfg(test)]
pub mod tests;

pub use self::errors::handle_task_error;
#[cfg(test)]
pub use self::executor::MockExecutor;
pub use self::executor::{AgentExecutor, RealExecutor, SpawnConfig};
pub use self::proposed::process_proposed_task;
pub use self::proposed::process_proposed_task_inner;
pub use self::ready::process_ready_task;
pub use self::ready::process_ready_task_inner;
pub use self::review::process_review_task;
pub use self::review::process_review_task_inner;
pub use self::spawner::{process_log_line, spawn_agent};

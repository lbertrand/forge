pub mod ready;
pub mod review;
pub mod spawner;
pub mod errors;

use std::path::Path;

#[derive(Clone, Copy)]
pub struct TaskPulsePaths<'a> {
    pub cwd: &'a Path,
    pub task_id: &'a str,
    pub task_path: &'a Path,
    pub workspace_path: &'a Path,
}

pub use self::ready::process_ready_task;
pub use self::review::process_review_task;
pub use self::spawner::{spawn_agent, sync_status_from_workspace, process_log_line};
pub use self::errors::handle_task_error;

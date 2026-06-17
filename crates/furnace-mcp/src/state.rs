use axum::response::sse::Event;
use forge_core::pure::task_machine::role::AgentRole;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{RwLock, mpsc};

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct SessionMetadata {
    pub role: AgentRole,
    pub scope: Option<String>,
    #[serde(skip)]
    #[serde(default = "default_transition_count")]
    pub transition_call_count: Arc<std::sync::atomic::AtomicU32>,
}

fn default_transition_count() -> Arc<std::sync::atomic::AtomicU32> {
    Arc::new(std::sync::atomic::AtomicU32::new(0))
}

pub type SessionRegistry = Arc<RwLock<HashMap<String, (mpsc::Sender<Event>, SessionMetadata)>>>;

#[derive(Clone)]
pub struct AppState {
    pub sessions: SessionRegistry,
    pub project_root: PathBuf,
    pub tool_call_count: Arc<std::sync::atomic::AtomicU32>,
    pub role: Option<AgentRole>,
    pub scope: Option<String>,
}

pub fn parse_role(s: &str) -> Option<AgentRole> {
    s.parse().ok()
}

fn get_role_from_env() -> Option<AgentRole> {
    forge_core::workspace::discovery::PathDiscovery::get_role().and_then(|s| parse_role(&s))
}

fn get_scope_from_env() -> Option<String> {
    forge_core::workspace::discovery::PathDiscovery::get_scope()
}

impl AppState {
    pub fn new(project_root: PathBuf) -> Self {
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root,
            tool_call_count: Arc::new(std::sync::atomic::AtomicU32::new(0)),
            role: get_role_from_env(),
            scope: get_scope_from_env(),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        let project_root = forge_core::workspace::discovery::PathDiscovery::find_forge_root();
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root,
            tool_call_count: Arc::new(std::sync::atomic::AtomicU32::new(0)),
            role: get_role_from_env(),
            scope: get_scope_from_env(),
        }
    }
}

#[derive(Deserialize, Serialize, Clone)]
pub struct MessageQuery {
    pub session_id: String,
    pub role: Option<String>,
    pub agent_role: Option<String>,
    pub scope: Option<String>,
    pub global_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    mod when_creating_app_state {
        use super::*;

        #[test]
        fn should_initialize_with_specified_project_root() {
            let temp = tempdir().unwrap();
            let state = AppState::new(temp.path().to_path_buf());
            assert_eq!(state.project_root, temp.path());
        }

        #[test]
        fn should_fallback_to_environment_variables_by_default() {
            let temp = tempdir().unwrap();
            forge_core::workspace::discovery::PathDiscovery::set_thread_root(Some(
                temp.path().to_path_buf(),
            ));
            let state = AppState::default();
            assert_eq!(state.project_root, temp.path());
            forge_core::workspace::discovery::PathDiscovery::set_thread_root(None);
        }

        #[test]
        fn should_allow_cloning_the_state_safely() {
            let temp = tempdir().unwrap();
            let state = AppState::new(temp.path().to_path_buf());
            let _clone = state.clone();
        }
    }
}

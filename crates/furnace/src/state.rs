use axum::response::sse::Event;
use forge_core::pure::task_machine::role::AgentRole;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use tokio::sync::mpsc;

#[derive(Clone)]
pub struct AppState {
    pub sessions: Arc<RwLock<HashMap<String, mpsc::Sender<Event>>>>,
    pub project_root: PathBuf,
    pub audit_log: Arc<forge_core::audit::AuditLog>,
    pub tool_call_count: Arc<std::sync::atomic::AtomicU32>,
    pub role: Option<AgentRole>,
    pub scope: Option<String>,
}

fn get_role_from_env() -> Option<AgentRole> {
    std::env::var("FORGE_AGENT_ROLE")
        .ok()
        .and_then(|s| match s.to_uppercase().as_str() {
            "FOREMAN" => Some(AgentRole::Foreman),
            "SMITH" => Some(AgentRole::Smith),
            "INSPECTOR" => Some(AgentRole::Inspector),
            "AUDITOR" => Some(AgentRole::Auditor),
            "ANALYST" => Some(AgentRole::Analyst),
            "PLANNER" => Some(AgentRole::Planner),
            "CHIEF" => Some(AgentRole::Chief),
            "GOVERNOR" => Some(AgentRole::Governor),
            _ => None,
        })
}

fn get_scope_from_env() -> Option<String> {
    std::env::var("FORGE_TASK_SCOPE").ok()
}

impl AppState {
    pub fn new(project_root: PathBuf) -> Self {
        let forge_dir = project_root.join("forge");
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root,
            audit_log: Arc::new(forge_core::audit::AuditLog::new(&forge_dir)),
            tool_call_count: Arc::new(std::sync::atomic::AtomicU32::new(0)),
            role: get_role_from_env(),
            scope: get_scope_from_env(),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        let project_root = std::env::var("FORGE_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|_| forge_core::workspace::WorkspaceManager::find_forge_root());
        let forge_dir = project_root.join("forge");
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root,
            audit_log: Arc::new(forge_core::audit::AuditLog::new(&forge_dir)),
            tool_call_count: Arc::new(std::sync::atomic::AtomicU32::new(0)),
            role: get_role_from_env(),
            scope: get_scope_from_env(),
        }
    }
}

#[derive(Deserialize, Serialize, Clone)]
pub struct MessageQuery {
    pub session_id: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_app_state_new() {
        let temp = tempdir().unwrap();
        let state = AppState::new(temp.path().to_path_buf());
        assert_eq!(state.project_root, temp.path());
    }

    #[test]
    fn test_app_state_default() {
        let _state = AppState::default();
    }

    #[test]
    fn test_app_state_clone() {
        let temp = tempdir().unwrap();
        let state = AppState::new(temp.path().to_path_buf());
        let _clone = state.clone();
    }
}

use axum::response::sse::Event;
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
}

impl AppState {
    pub fn new(project_root: PathBuf) -> Self {
        let forge_dir = project_root.join("forge");
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root,
            audit_log: Arc::new(forge_core::audit::AuditLog::new(&forge_dir)),
            tool_call_count: Arc::new(std::sync::atomic::AtomicU32::new(0)),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        let project_root = forge_core::workspace::WorkspaceManager::find_forge_root();
        let forge_dir = project_root.join("forge");
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root,
            audit_log: Arc::new(forge_core::audit::AuditLog::new(&forge_dir)),
            tool_call_count: Arc::new(std::sync::atomic::AtomicU32::new(0)),
        }
    }
}

#[derive(Deserialize, Serialize, Clone)]
pub struct MessageQuery {
    pub session_id: String,
}

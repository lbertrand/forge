use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::Command;

thread_local! {
    static FORGE_ROOT_THREAD_OVERRIDE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    static FORGE_AGENT_ROLE_THREAD_OVERRIDE: RefCell<Option<String>> = const { RefCell::new(None) };
    static FORGE_TASK_SCOPE_THREAD_OVERRIDE: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub struct PathDiscovery;

impl PathDiscovery {
    pub fn set_thread_root(path: Option<PathBuf>) {
        FORGE_ROOT_THREAD_OVERRIDE.with(|r| {
            *r.borrow_mut() = path;
        });
    }

    pub fn set_thread_role(role: Option<String>) {
        FORGE_AGENT_ROLE_THREAD_OVERRIDE.with(|r| {
            *r.borrow_mut() = role;
        });
    }

    pub fn set_thread_scope(scope: Option<String>) {
        FORGE_TASK_SCOPE_THREAD_OVERRIDE.with(|s| {
            *s.borrow_mut() = scope;
        });
    }

    pub fn get_role() -> Option<String> {
        if let Some(role) = FORGE_AGENT_ROLE_THREAD_OVERRIDE.with(|r| r.borrow().clone()) {
            return Some(role);
        }
        std::env::var("FORGE_AGENT_ROLE").ok()
    }

    pub fn get_scope() -> Option<String> {
        if let Some(scope) = FORGE_TASK_SCOPE_THREAD_OVERRIDE.with(|s| s.borrow().clone()) {
            return Some(scope);
        }
        std::env::var("FORGE_TASK_SCOPE").ok()
    }

    pub fn get_global_id() -> Option<String> {
        if let Some(scope) = FORGE_TASK_SCOPE_THREAD_OVERRIDE.with(|s| s.borrow().clone()) {
            return Some(scope);
        }
        std::env::var("FORGE_GLOBAL_ID").ok()
    }

    pub fn find_forge_root() -> PathBuf {
        Self::find_forge_root_opt()
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
    }

    pub fn find_forge_root_opt() -> Option<PathBuf> {
        // Thread-local override takes priority (RE-101)
        if let Some(root) = FORGE_ROOT_THREAD_OVERRIDE.with(|r| r.borrow().clone()) {
            return Some(root);
        }

        if let Ok(root) = std::env::var("FORGE_ROOT") {
            return Some(PathBuf::from(root));
        }
        let start_path = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        Self::find_forge_root_from(&start_path)
    }

    pub fn find_forge_root_from<P: AsRef<Path>>(path: P) -> Option<PathBuf> {
        let mut curr = Some(path.as_ref());
        while let Some(path) = curr {
            if path.join(".git").is_dir() {
                return Some(path.to_path_buf());
            }
            if path.join(".git").is_file() {
                curr = path.parent();
                continue;
            }
            // Allow discovery based on the presence of the forge/ registry directory.
            // This enables tests using temporary directories without git init
            // to still resolve their local "forge" root correctly.
            if path.join("forge").is_dir() {
                return Some(path.to_path_buf());
            }
            curr = path.parent();
        }
        None
    }

    pub fn find_git_root_from<P: AsRef<Path>>(path: P) -> Option<PathBuf> {
        let path = path.as_ref();
        let search_dir = if path.is_file() {
            path.parent().unwrap_or(path)
        } else {
            path
        };

        let output = Command::new("git")
            .arg("-C")
            .arg(search_dir)
            .args(["rev-parse", "--show-toplevel"])
            .output()
            .ok()?;

        if output.status.success() {
            let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
            Some(PathBuf::from(path_str))
        } else {
            None
        }
    }
}

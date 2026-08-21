use std::cell::RefCell;
use std::path::{Path, PathBuf};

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
            if path.join(".git").is_dir() || path.join(".git").is_file() {
                return Some(path.to_path_buf());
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

    /// Walks up to the nearest work-tree root, the same answer
    /// `git rev-parse --show-toplevel` gives, without spawning git.
    ///
    /// A work-tree root always carries a `.git` entry: a directory for an ordinary
    /// clone, a file containing `gitdir:` for a linked worktree. Both are matched,
    /// so a task worktree resolves to itself rather than to the main checkout,
    /// which is what the shelled-out version did too.
    pub fn find_git_root_from<P: AsRef<Path>>(path: P) -> Option<PathBuf> {
        let path = path.as_ref();
        let search_dir = if path.is_file() {
            path.parent().unwrap_or(path)
        } else {
            path
        };

        let mut curr = Some(search_dir);
        while let Some(dir) = curr {
            let dot_git = dir.join(".git");
            if dot_git.is_dir() || dot_git.is_file() {
                return Some(dir.to_path_buf());
            }
            curr = dir.parent();
        }
        None
    }
}

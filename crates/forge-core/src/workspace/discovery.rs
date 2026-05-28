use std::path::{Path, PathBuf};
use std::process::Command;

pub struct PathDiscovery;

impl PathDiscovery {
    pub fn find_forge_root() -> PathBuf {
        Self::find_forge_root_opt()
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
    }

    pub fn find_forge_root_opt() -> Option<PathBuf> {
        if let Ok(root) = std::env::var("FORGE_ROOT") {
            return Some(PathBuf::from(root));
        }
        let start_path = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        Self::find_forge_root_from(&start_path)
    }

    pub fn find_forge_root_from<P: AsRef<Path>>(path: P) -> Option<PathBuf> {
        let mut curr = Some(path.as_ref());
        while let Some(path) = curr {
            if path.join(".git").exists() {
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

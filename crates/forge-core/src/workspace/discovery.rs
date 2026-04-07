use std::path::{Path, PathBuf};
use std::process::Command;

pub struct PathDiscovery;

impl PathDiscovery {
    pub fn find_forge_root() -> PathBuf {
        Self::find_forge_root_opt()
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
    }

    pub fn find_forge_root_opt() -> Option<PathBuf> {
        let start_path = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        Self::find_forge_root_from(&start_path)
    }

    pub fn find_forge_root_from<P: AsRef<Path>>(path: P) -> Option<PathBuf> {
        let mut curr = Some(path.as_ref());

        while let Some(p) = curr {
            if p.join("forge").is_dir() {
                return Some(p.to_path_buf());
            }
            curr = p.parent();
        }

        Self::find_git_root_from(path)
    }

    pub fn find_git_root_from<P: AsRef<Path>>(path: P) -> Option<PathBuf> {
        let output = Command::new("git")
            .arg("-C")
            .arg(path.as_ref())
            .args(["rev-parse", "--show-toplevel"])
            .output()
            .ok()?;

        if output.status.success() {
            let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return Some(PathBuf::from(path_str));
        }

        let mut curr = Some(path.as_ref());
        while let Some(path) = curr {
            if path.join(".git").exists() {
                return Some(path.to_path_buf());
            }
            curr = path.parent();
        }
        None
    }
}

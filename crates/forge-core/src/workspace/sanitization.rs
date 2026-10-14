use anyhow::{Result, anyhow};
use std::path::Path;
use std::process::Command;

pub trait GitRunner: Send + Sync {
    fn run_git_cmd(&self, path: &Path, args: &[&str]) -> Result<std::process::Output>;

    /// Whether `path` sits inside a git work tree.
    ///
    /// Kept on this trait rather than inlined at the call sites so that test
    /// doubles can still control the answer. The default answers from the
    /// filesystem instead of spawning `rev-parse --is-inside-work-tree`: a
    /// work-tree root always carries a `.git` entry, a directory for an ordinary
    /// clone and a file for a linked worktree.
    fn is_inside_work_tree(&self, path: &Path) -> bool {
        let mut curr = Some(path);
        while let Some(dir) = curr {
            let dot_git = dir.join(".git");
            if dot_git.is_dir() || dot_git.is_file() {
                return true;
            }
            curr = dir.parent();
        }
        false
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct RealGitRunner;

impl GitRunner for RealGitRunner {
    fn run_git_cmd(&self, path: &Path, args: &[&str]) -> Result<std::process::Output> {
        let output = Command::new("git")
            .arg("-C")
            .arg(path)
            .args(args)
            .output()
            .map_err(|e| anyhow!("Failed to execute 'git' on {}: {}", path.display(), e))?;
        Ok(output)
    }
}

pub struct Sanitizer;

impl Sanitizer {
    pub fn is_path_sanitary(path: &Path) -> Result<bool> {
        Self::is_path_sanitary_ext(path, &RealGitRunner)
    }

    pub fn is_path_sanitary_ext<G: GitRunner>(path: &Path, git: &G) -> Result<bool> {
        let output = git.run_git_cmd(path, &["status", "--porcelain", "--", "."])?;

        if !output.status.success() {
            return Err(anyhow!(
                "Git status failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        Ok(output.stdout.is_empty())
    }

    pub fn sanitize(path: &Path) -> Result<()> {
        Self::sanitize_ext(path, &RealGitRunner)
    }

    pub fn sanitize_ext<G: GitRunner>(path: &Path, git: &G) -> Result<()> {
        let output = git.run_git_cmd(path, &["clean", "-fd"])?;

        if !output.status.success() {
            return Err(anyhow!(
                "Git clean failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        Ok(())
    }
}

// Only the in-memory MockGitRunner below needs these.
#[cfg(test)]
use std::collections::HashMap;
#[cfg(test)]
use std::path::PathBuf;
#[cfg(test)]
use std::sync::{Arc, Mutex};

#[cfg(test)]
#[derive(Clone, Debug)]
pub struct MockGitRunner {
    pub is_sanitary: Arc<Mutex<bool>>,
    pub is_inside_work_tree: Arc<Mutex<bool>>,
    pub current_branch: Arc<Mutex<String>>,
    pub worktrees: Arc<Mutex<HashMap<PathBuf, String>>>,
    pub staged_files: Arc<Mutex<Vec<PathBuf>>>,
    pub commit_messages: Arc<Mutex<Vec<String>>>,
    pub merged_branches: Arc<Mutex<Vec<(String, String)>>>,
    pub deleted_branches: Arc<Mutex<Vec<String>>>,
}

#[cfg(test)]
impl Default for MockGitRunner {
    fn default() -> Self {
        Self {
            is_sanitary: Arc::new(Mutex::new(true)),
            is_inside_work_tree: Arc::new(Mutex::new(true)),
            current_branch: Arc::new(Mutex::new("main".to_string())),
            worktrees: Arc::new(Mutex::new(HashMap::new())),
            staged_files: Arc::new(Mutex::new(Vec::new())),
            commit_messages: Arc::new(Mutex::new(Vec::new())),
            merged_branches: Arc::new(Mutex::new(Vec::new())),
            deleted_branches: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

#[cfg(test)]
impl MockGitRunner {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_sanitary(self, sanitary: bool) -> Self {
        *self.is_sanitary.lock().unwrap() = sanitary;
        self
    }

    pub fn with_inside_work_tree(self, inside: bool) -> Self {
        *self.is_inside_work_tree.lock().unwrap() = inside;
        self
    }
}

#[cfg(test)]
impl GitRunner for MockGitRunner {
    fn is_inside_work_tree(&self, _path: &Path) -> bool {
        *self.is_inside_work_tree.lock().unwrap()
    }

    fn run_git_cmd(&self, _path: &Path, args: &[&str]) -> Result<std::process::Output> {
        #[cfg(unix)]
        let ok_status = {
            use std::os::unix::process::ExitStatusExt;
            std::process::ExitStatus::from_raw(0)
        };
        #[cfg(unix)]
        let err_status = {
            use std::os::unix::process::ExitStatusExt;
            std::process::ExitStatus::from_raw(1)
        };

        #[cfg(windows)]
        let ok_status = unsafe { std::mem::transmute(0i32) };
        #[cfg(windows)]
        let err_status = unsafe { std::mem::transmute(1i32) };

        if args.contains(&"status") {
            let sanitary = *self.is_sanitary.lock().unwrap();
            let stdout = if sanitary {
                vec![]
            } else {
                b" M modified.txt\n".to_vec()
            };
            return Ok(std::process::Output {
                status: if *self.is_inside_work_tree.lock().unwrap() {
                    ok_status
                } else {
                    err_status
                },
                stdout,
                stderr: vec![],
            });
        }

        if args.contains(&"--is-inside-work-tree") {
            let inside = *self.is_inside_work_tree.lock().unwrap();
            return Ok(std::process::Output {
                status: if inside { ok_status } else { err_status },
                stdout: if inside { b"true\n".to_vec() } else { vec![] },
                stderr: vec![],
            });
        }

        if args.contains(&"rev-parse") && args.contains(&"HEAD") {
            let branch = self.current_branch.lock().unwrap().clone();
            return Ok(std::process::Output {
                status: ok_status,
                stdout: format!("{branch}\n").into_bytes(),
                stderr: vec![],
            });
        }

        if args.contains(&"clean") {
            *self.is_sanitary.lock().unwrap() = true;
            return Ok(std::process::Output {
                status: ok_status,
                stdout: vec![],
                stderr: vec![],
            });
        }

        // Matched on the subcommand, not anywhere in the args: `worktree add`
        // contains "add" too and must not be mistaken for staging a file.
        if args.first() == Some(&"add") {
            let mut staged = self.staged_files.lock().unwrap();
            for arg in args.iter().skip(1) {
                if !arg.starts_with('-') {
                    staged.push(PathBuf::from(arg));
                }
            }
            return Ok(std::process::Output {
                status: ok_status,
                stdout: vec![],
                stderr: vec![],
            });
        }

        if args.contains(&"diff") && args.contains(&"--cached") {
            let staged = self.staged_files.lock().unwrap();
            let has_staged = !staged.is_empty();
            // `--exit-code` mirrors diff(1): 0 means no differences, 1 means there
            // are staged differences to commit.
            return Ok(std::process::Output {
                status: if has_staged { err_status } else { ok_status },
                stdout: vec![],
                stderr: vec![],
            });
        }

        if args.contains(&"commit") {
            if let Some(pos) = args.iter().position(|&a| a == "-m")
                && pos + 1 < args.len()
            {
                self.commit_messages
                    .lock()
                    .unwrap()
                    .push(args[pos + 1].to_string());
            }
            self.staged_files.lock().unwrap().clear();
            return Ok(std::process::Output {
                status: ok_status,
                stdout: b"[main 1234567] commit\n".to_vec(),
                stderr: vec![],
            });
        }

        if args.contains(&"worktree") {
            if args.contains(&"add") {
                if let Some(pos) = args.iter().position(|&a| a == "-b")
                    && pos + 1 < args.len()
                {
                    let branch = args[pos + 1];
                    let wt_path = PathBuf::from(args.last().unwrap_or(&""));
                    self.worktrees
                        .lock()
                        .unwrap()
                        .insert(wt_path, branch.to_string());
                }
            } else if args.contains(&"remove") {
                let wt_path = PathBuf::from(args.last().unwrap_or(&""));
                self.worktrees.lock().unwrap().remove(&wt_path);
            }
            return Ok(std::process::Output {
                status: ok_status,
                stdout: vec![],
                stderr: vec![],
            });
        }

        if args.contains(&"branch") && args.contains(&"-D") {
            if let Some(name) = args.last() {
                self.deleted_branches
                    .lock()
                    .unwrap()
                    .push((*name).to_string());
            }
            return Ok(std::process::Output {
                status: ok_status,
                stdout: vec![],
                stderr: vec![],
            });
        }

        if args.contains(&"merge-base") {
            let branch = args.get(args.len() - 2).unwrap_or(&"");
            let target = args.last().unwrap_or(&"");
            let is_merged = self
                .merged_branches
                .lock()
                .unwrap()
                .contains(&(branch.to_string(), target.to_string()));
            return Ok(std::process::Output {
                status: if is_merged { ok_status } else { err_status },
                stdout: vec![],
                stderr: vec![],
            });
        }

        Ok(std::process::Output {
            status: ok_status,
            stdout: vec![],
            stderr: vec![],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_real_git_runner_executes_git_command() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        Command::new("git").arg("init").arg(path).output().unwrap();

        let runner = RealGitRunner;
        let is_sanitary = Sanitizer::is_path_sanitary_ext(path, &runner).unwrap();
        assert!(is_sanitary);
    }

    #[test]
    fn test_mock_git_runner_in_memory_lifecycle() {
        let runner = MockGitRunner::new().with_sanitary(false);
        let path = Path::new("/virtual/repo");

        let is_sanitary = Sanitizer::is_path_sanitary_ext(path, &runner).unwrap();
        assert!(!is_sanitary);

        Sanitizer::sanitize_ext(path, &runner).unwrap();
        let is_sanitary_after = Sanitizer::is_path_sanitary_ext(path, &runner).unwrap();
        assert!(is_sanitary_after);
    }
}

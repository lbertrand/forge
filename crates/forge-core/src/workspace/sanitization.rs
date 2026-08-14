use anyhow::{Result, anyhow};
use std::path::Path;
use std::process::Command;

pub trait GitRunner: Send + Sync {
    fn run_git_cmd(&self, path: &Path, args: &[&str]) -> Result<std::process::Output>;
}

#[derive(Clone, Copy, Default, Debug)]
pub struct RealGitRunner;

impl GitRunner for RealGitRunner {
    fn run_git_cmd(&self, path: &Path, args: &[&str]) -> Result<std::process::Output> {
        let output = Command::new("git")
            .arg("-C")
            .arg(path)
            .args(args)
            .output()?;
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
        let output = Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["clean", "-fd"])
            .output()?;

        if !output.status.success() {
            return Err(anyhow!(
                "Git clean failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        Ok(())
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
}

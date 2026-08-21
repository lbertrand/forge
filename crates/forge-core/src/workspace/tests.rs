use super::*;
use crate::test_utils::SERIAL_TEST;
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::tempdir;

fn setup_basic_repo(path: &Path) {
    Command::new("git")
        .arg("-C")
        .arg(path)
        .arg("init")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["config", "user.email", "t@e.com"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["config", "user.name", "t"])
        .output()
        .unwrap();

    let file_path = path.join("initial.txt");
    fs::write(&file_path, "initial").unwrap();

    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["add", "."])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["commit", "-m", "initial"])
        .output()
        .unwrap();
}

#[cfg(test)]
mod suite {
    use super::*;

    mod when_using_git_manager {
        use super::*;

        #[tokio::test]
        async fn should_commit_individual_files_correctly() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let repo_dir = temp.path().join("repo");
            fs::create_dir_all(&repo_dir).unwrap();
            setup_basic_repo(&repo_dir);

            let manager = GitManager::new(repo_dir.clone());
            let file_path = repo_dir.join("test.txt");
            fs::write(&file_path, "content").unwrap();

            // 1. Success commit
            manager.commit_file(&file_path, "feat: test").unwrap();

            // 2. No changes commit (nothing to commit)
            manager.commit_file(&file_path, "feat: test again").unwrap();

            // 3. Staging failure
            let manager3 = GitManager::new(repo_dir.clone());
            assert!(
                manager3
                    .commit_file(&repo_dir.join("NON_EXISTENT"), "msg")
                    .is_err()
            );

            // 4. get_worktree_branch failure
            let wt_missing = temp.path().join("missing_wt");
            assert!(manager3.get_worktree_branch(&wt_missing).is_err());
        }

        #[tokio::test]
        async fn should_check_if_branches_are_merged() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let repo_dir = temp.path().join("repo");
            fs::create_dir_all(&repo_dir).unwrap();
            setup_basic_repo(&repo_dir);

            let manager = GitManager::new(repo_dir.clone());

            // Current HEAD is ancestor of HEAD
            assert!(manager.is_branch_merged("HEAD", "HEAD").unwrap());

            // Non-existent branch
            assert!(!manager.is_branch_merged("non-existent", "HEAD").unwrap());
        }

        #[tokio::test]
        async fn should_fail_commit_all_on_non_git_directories() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let non_git = temp.path().to_path_buf();
            let manager = GitManager::new(non_git.clone());
            // Not a git repo
            assert!(manager.commit_all("test").is_err());
        }

        #[tokio::test]
        async fn should_fail_merged_check_on_non_git_directories() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let non_git = temp.path().to_path_buf();
            let manager = GitManager::new(non_git.clone());
            // Not a git repo
            assert!(manager.is_branch_merged("main", "HEAD").is_err());
        }

        #[test]
        fn should_indicate_if_path_is_inside_git_work_tree() {
            let temp = tempdir().unwrap();
            let path = temp.path();
            let manager = GitManager::new(path.to_path_buf());
            assert!(!manager.is_inside_work_tree());
        }

        #[tokio::test]
        async fn should_commit_all_staged_changes_successfully() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let repo_dir = temp.path().join("repo");
            fs::create_dir_all(&repo_dir).unwrap();
            setup_basic_repo(&repo_dir);

            let manager = GitManager::new(repo_dir.clone());

            // Create registry dir and a file
            let registry_dir = repo_dir.join("forge/registry");
            fs::create_dir_all(&registry_dir).unwrap();
            fs::write(registry_dir.join("test.json"), "{}").unwrap();

            // 1. Success commit all
            manager.commit_all("chore: test commit all").unwrap();

            // 2. No changes commit all
            manager.commit_all("chore: test again").unwrap();
        }

        #[tokio::test]
        async fn should_indicate_inside_work_tree_on_real_repo() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let repo_dir = temp.path().join("repo");
            fs::create_dir_all(&repo_dir).unwrap();
            setup_basic_repo(&repo_dir);

            let manager = GitManager::new(repo_dir);
            assert!(manager.is_inside_work_tree());
        }

        #[tokio::test]
        async fn should_fail_adding_or_removing_invalid_worktree_paths() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let repo_dir = temp.path().join("repo");
            fs::create_dir_all(&repo_dir).unwrap();
            setup_basic_repo(&repo_dir);

            let manager = GitManager::new(repo_dir.clone());

            // 1. Add worktree failure (invalid path)
            assert!(
                manager
                    .add_worktree("B1-T1", Path::new("/invalid/path"))
                    .is_err()
            );

            // 2. Remove worktree failure (invalid path)
            assert!(manager.remove_worktree(Path::new("/invalid/path")).is_err());

            // 3. commit_file fail (not git repo)
            let non_git = temp.path().join("non_git");
            fs::create_dir_all(&non_git).unwrap();
            let manager_fail = GitManager::new(non_git.clone());
            assert!(
                manager_fail
                    .commit_file(Path::new("test.txt"), "msg")
                    .is_err()
            );

            // 4. Staging failure in commit_file
            assert!(
                manager
                    .commit_file(&repo_dir.join("MISSING"), "msg")
                    .is_err()
            );
        }

        #[test]
        fn should_fail_committing_non_existent_file() {
            let temp = tempdir().unwrap();
            let repo_dir = temp.path().join("repo");
            fs::create_dir_all(&repo_dir).unwrap();
            let _repo = git2::Repository::init(&repo_dir).unwrap();

            let manager = GitManager::new(repo_dir.clone());
            let res = manager.commit_file(&repo_dir.join("MISSING"), "msg");
            assert!(res.is_err());
        }

        #[test]
        fn should_fail_commit_all_when_registry_is_missing() {
            let temp = tempdir().unwrap();
            let repo_dir = temp.path().join("repo");
            fs::create_dir_all(&repo_dir).unwrap();
            let _repo = git2::Repository::init(&repo_dir).unwrap();

            let manager = GitManager::new(repo_dir.clone());
            let res = manager.commit_all("msg");
            assert!(res.is_err());
        }

        #[tokio::test]
        async fn should_handle_no_changes_commit_all_gracefully() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let repo_dir = temp.path().join("repo");
            fs::create_dir_all(&repo_dir).unwrap();
            setup_basic_repo(&repo_dir);

            // Create registry dir but no files to ensure git add has nothing new
            let reg_dir = repo_dir.join("forge/registry");
            fs::create_dir_all(&reg_dir).unwrap();

            let manager = GitManager::new(repo_dir);
            let res = manager.commit_all("nothing");
            assert!(res.is_ok());
        }
    }

    mod when_using_sanitizer {
        use super::*;

        #[tokio::test]
        async fn should_report_error_for_non_git_directories() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let non_git = temp.path().to_path_buf();
            fs::create_dir_all(&non_git).unwrap();

            // 1. is_path_sanitary fail (not a git repo)
            assert!(Sanitizer::is_path_sanitary(&non_git).is_err());

            // 2. sanitize fail (not a git repo)
            assert!(Sanitizer::sanitize(&non_git).is_err());
        }
    }

    mod when_discovering_paths {
        use super::*;

        /// A linked worktree's `.git` is a *file*, not a directory. The discovery
        /// walk has to match both, and has to stop at the worktree rather than
        /// climbing to the main checkout -- which is what `rev-parse
        /// --show-toplevel` reported when this shelled out to git.
        #[tokio::test]
        async fn should_resolve_a_linked_worktree_to_itself() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let repo_dir = temp.path().join("repo");
            fs::create_dir_all(&repo_dir).unwrap();
            setup_basic_repo(&repo_dir);

            let worktree = temp.path().join("wt");
            let manager = WorkspaceManager::new(&repo_dir);
            manager.add_worktree("task/T01", &worktree).unwrap();

            assert!(
                worktree.join(".git").is_file(),
                "a linked worktree marks itself with a .git file"
            );

            let found = PathDiscovery::find_git_root_from(&worktree).unwrap();
            assert_eq!(
                found.canonicalize().unwrap(),
                worktree.canonicalize().unwrap(),
                "must resolve to the worktree, not the main checkout"
            );

            // A file inside the worktree resolves the same way.
            let nested = worktree.join("nested/deep.txt");
            fs::create_dir_all(nested.parent().unwrap()).unwrap();
            fs::write(&nested, "x").unwrap();
            let from_file = PathDiscovery::find_git_root_from(&nested).unwrap();
            assert_eq!(
                from_file.canonicalize().unwrap(),
                worktree.canonicalize().unwrap()
            );
        }

        #[tokio::test]
        async fn should_return_none_outside_any_repository() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let plain = temp.path().join("no-repo-here");
            fs::create_dir_all(&plain).unwrap();

            assert!(PathDiscovery::find_git_root_from(&plain).is_none());
        }

        #[tokio::test]
        async fn should_locate_git_root_directory() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let repo_dir = temp.path().join("repo");
            fs::create_dir_all(&repo_dir).unwrap();
            setup_basic_repo(&repo_dir);

            let git_root = PathDiscovery::find_git_root_from(&repo_dir).unwrap();
            assert_eq!(
                git_root.canonicalize().unwrap(),
                repo_dir.canonicalize().unwrap()
            );
        }

        #[tokio::test]
        async fn should_locate_forge_root_from_nested_directories() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let root = temp.path().to_path_buf();
            Command::new("git")
                .arg("init")
                .current_dir(&root)
                .output()
                .unwrap();

            fs::create_dir_all(root.join("forge")).unwrap();
            let sub = root.join("a/b/c");
            fs::create_dir_all(&sub).unwrap();

            let old_cwd = std::env::current_dir().unwrap();
            std::env::set_current_dir(&sub).unwrap();

            let found = PathDiscovery::find_forge_root();
            assert!(found.join("forge").is_dir());

            std::env::set_current_dir(old_cwd).unwrap();
        }

        #[test]
        fn should_fallback_manually_to_find_git_root() {
            let temp = tempdir().unwrap();
            let root = temp.path().to_path_buf();
            Command::new("git")
                .arg("init")
                .current_dir(&root)
                .output()
                .unwrap();

            let sub = root.join("a/b/c");
            fs::create_dir_all(&sub).unwrap();

            let found = PathDiscovery::find_git_root_from(&sub).unwrap();
            assert!(found.join(".git").exists());
        }

        #[test]
        fn should_return_none_if_no_git_root_is_found() {
            let temp = tempdir().unwrap();
            let root = temp.path();
            let found = PathDiscovery::find_git_root_from(root);
            assert!(found.is_none());
        }
    }

    mod when_using_workspace_manager {
        use super::*;

        /// `with_runner` exists so a whole WorkspaceManager can be driven without
        /// touching git. The in-memory runner's fidelity is pinned separately by
        /// the GitRunner contract tests.
        #[tokio::test]
        async fn should_run_against_an_in_memory_runner() {
            let mock = crate::workspace::sanitization::MockGitRunner::new();
            let commits = mock.commit_messages.clone();
            let worktrees = mock.worktrees.clone();

            // A path that does not exist: nothing here may reach the filesystem.
            let manager = WorkspaceManager::with_runner("/virtual/repo", mock);

            assert!(manager.is_inside_work_tree());

            let workspace = manager.provision_workspace("S0001-B001-T01").unwrap();
            assert_eq!(
                worktrees
                    .lock()
                    .unwrap()
                    .get(&workspace)
                    .map(String::as_str),
                Some("task/S0001-B001-T01"),
                "provision_workspace must create the branch through the runner"
            );

            manager
                .commit_file(Path::new("forge/registry/manifest.json"), "chore: update")
                .unwrap();
            assert_eq!(commits.lock().unwrap().as_slice(), ["chore: update"]);

            assert!(
                !workspace.exists(),
                "nothing should have been written to disk"
            );
        }

        #[tokio::test]
        async fn should_report_error_on_non_git_repositories() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let non_git = temp.path().to_path_buf();
            let manager = WorkspaceManager::new(non_git.clone());

            assert!(manager.is_sanitary().is_err());
        }

        #[tokio::test]
        async fn should_fail_pruning_worktrees_on_non_git_repositories() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let non_git = temp.path().to_path_buf();
            let manager = WorkspaceManager::new(non_git.clone());

            assert!(manager.prune_worktree_safe("B1", "T1").is_err());
        }

        #[tokio::test]
        async fn should_add_worktree_successfully() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let repo_dir = temp.path().join("repo");
            fs::create_dir_all(&repo_dir).unwrap();
            setup_basic_repo(&repo_dir);

            let manager = WorkspaceManager::new(repo_dir.clone());
            let wt_path = temp.path().join("wt1");

            manager.add_worktree("B1-T1", &wt_path).unwrap();
            assert!(wt_path.exists());
            assert!(wt_path.join("initial.txt").exists());
        }

        #[tokio::test]
        async fn should_remove_worktree_successfully() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let repo_dir = temp.path().join("repo");
            fs::create_dir_all(&repo_dir).unwrap();
            setup_basic_repo(&repo_dir);

            let manager = WorkspaceManager::new(repo_dir.clone());
            let wt_path = temp.path().join("wt1");

            manager.add_worktree("B1-T1", &wt_path).unwrap();
            manager.remove_worktree(&wt_path).unwrap();
            assert!(!wt_path.exists());
        }

        #[tokio::test]
        async fn should_provision_existing_runtime_workspace() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let repo_dir = temp.path().join("repo");
            fs::create_dir_all(&repo_dir).unwrap();
            setup_basic_repo(&repo_dir);

            let manager = WorkspaceManager::new(&repo_dir);
            let ws_path = repo_dir.join("forge/_runtime/workspaces/T1");
            fs::create_dir_all(&ws_path).unwrap();

            let res = manager.provision_workspace("T1").unwrap();
            assert_eq!(res.canonicalize().unwrap(), ws_path.canonicalize().unwrap());
        }

        #[tokio::test]
        async fn should_fail_review_readiness_check_if_workspace_is_dirty() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let repo_dir = temp.path().join("repo");
            fs::create_dir_all(&repo_dir).unwrap();
            setup_basic_repo(&repo_dir);

            let manager = WorkspaceManager::new(&repo_dir);
            fs::write(repo_dir.join("dirty.txt"), "dirty").unwrap();

            assert!(manager.verify_review_readiness().is_err());
        }

        #[tokio::test]
        async fn should_expose_correct_sanitization_and_worktree_helper_statuses() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let repo_dir = temp.path().join("repo");
            fs::create_dir_all(&repo_dir).unwrap();
            setup_basic_repo(&repo_dir);

            let manager = WorkspaceManager::new(&repo_dir);
            assert!(manager.is_inside_work_tree());

            let is_sanitary = manager.is_sanitary().unwrap();
            assert!(is_sanitary);
            assert!(manager.sanitize().is_ok());
        }

        #[tokio::test]
        async fn should_prevent_pruning_unmerged_or_unsanitary_worktrees() {
            let _guard = SERIAL_TEST.lock().await.unwrap();
            let temp = tempdir().unwrap();
            let repo_dir = temp.path().join("repo");
            fs::create_dir_all(&repo_dir).unwrap();
            setup_basic_repo(&repo_dir);

            let manager = WorkspaceManager::new(&repo_dir);
            let wt_path = temp.path().join("wt1");

            // 1. Create worktree on a new branch WITH A NEW COMMIT NOT merged into main
            manager.add_worktree("feature-branch", &wt_path).unwrap();

            fs::write(wt_path.join("feature.txt"), "feature").unwrap();
            Command::new("git")
                .arg("-C")
                .arg(&wt_path)
                .args(["add", "feature.txt"])
                .output()
                .unwrap();
            Command::new("git")
                .arg("-C")
                .arg(&wt_path)
                .args(["commit", "-m", "feature commit"])
                .output()
                .unwrap();

            // Should fail because feature-branch is not merged into main
            let res = manager.prune_worktree_safe(&wt_path, "main");
            let err_msg = res.unwrap_err().to_string();
            assert!(
                err_msg.contains("is not merged"),
                "Expected is not merged error, got: {err_msg}"
            );

            // 2. Test unsanitary fail (even if merged)
            fs::write(wt_path.join("untracked.txt"), "new").unwrap();
            let res2 = manager.prune_worktree_safe(&wt_path, "feature-branch");
            let err_msg2 = res2.unwrap_err().to_string();
            assert!(
                err_msg2.contains("has untracked files"),
                "Expected untracked files error, got: {err_msg2}"
            );
        }
    }
}

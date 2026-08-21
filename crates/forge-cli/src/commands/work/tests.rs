use crate::commands::work::orchestrator::run_with_writer_inner;
use crate::commands::work::worker::executor::MockExecutor;
use forge_core::registry::{self, Task, TaskStatus};
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::tempdir;

pub fn setup_test_agents(path: &Path) {
    let agent_dir = path.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::create_dir_all(path.join("forge/_runtime")).unwrap();

    // Create furnace lock so auto-launch returns immediately in tests
    fs::write(path.join("forge/_runtime/furnace.lock"), "1234").unwrap();

    let agent_md = "# AGENT: TEST\nforge/protocol.md";
    fs::write(agent_dir.join("foreman.md"), agent_md).unwrap();
    fs::write(agent_dir.join("smith.md"), agent_md).unwrap();
    fs::write(agent_dir.join("inspector.md"), agent_md).unwrap();
    fs::write(agent_dir.join("auditor.md"), agent_md).unwrap();
    fs::write(agent_dir.join("chief.md"), agent_md).unwrap();
    fs::write(agent_dir.join("planner.md"), agent_md).unwrap();
}

pub fn setup_test_specs_and_blueprints(path: &Path) {
    let reg_dir = path.join("forge/registry");
    let spec_dir = reg_dir.join("specifications/S0001");
    let bp_dir = spec_dir.join("blueprints/B001");
    fs::create_dir_all(&bp_dir).unwrap();
    fs::write(
        spec_dir.join("specification.md"),
        "# S0001\nStatus: APPROVED",
    )
    .unwrap();
    fs::write(bp_dir.join("blueprint.md"), "# B001\nStatus: APPROVED").unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();
}

/// Runs `git` inside a template repository under construction, asserting success.
pub(crate) fn git_in(path: &Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(path)
        // fsmonitor would leave a daemon socket inside .git, which cannot be copied.
        .args(["-c", "core.fsmonitor=false"])
        .args(args)
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "git {:?} failed while building a template repo: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
}

/// `git init`, plus the settings that stop a template repository from mutating
/// itself. Background maintenance and fsmonitor both rewrite or lock files inside
/// `.git`, which races with tests copying it.
pub(crate) fn init_quiescent_repo(path: &Path, extra_init_args: &[&str]) {
    let mut init = vec!["init"];
    init.extend_from_slice(extra_init_args);
    git_in(path, &init);

    git_in(path, &["config", "core.fsmonitor", "false"]);
    git_in(path, &["config", "maintenance.auto", "false"]);
    git_in(path, &["config", "gc.auto", "0"]);
}

/// Copies a prepared template's `.git` into `to`, making it a git repository
/// without spawning git. Skips lock files, which git recreates as needed, and
/// anything that is neither a regular file nor a directory.
pub(crate) fn copy_git_dir(template_root: &Path, to: &Path) {
    copy_tree(&template_root.join(".git"), &to.join(".git"));
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();

    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();

        if Path::new(&name)
            .extension()
            .is_some_and(|ext| ext == "lock")
        {
            continue;
        }

        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let target = to.join(&name);

        if file_type.is_dir() {
            copy_tree(&entry.path(), &target);
        } else if file_type.is_file() {
            // Loose objects are stored read-only, so an existing target would
            // refuse to be overwritten.
            if target.exists() {
                let _ = fs::remove_file(&target);
            }
            fs::copy(entry.path(), &target).unwrap_or_else(|e| {
                panic!("failed to copy {:?} to {:?}: {}", entry.path(), target, e)
            });
        }
    }
}

/// A repository with a commit identity and one empty commit, built once per test
/// binary. The template dir lives for the process, so it is not reclaimed until
/// the OS cleans its temp directory.
fn empty_commit_template() -> &'static Path {
    static TEMPLATE: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();

    TEMPLATE
        .get_or_init(|| {
            let dir = tempdir().unwrap();
            let path = dir.path();

            init_quiescent_repo(path, &[]);
            git_in(path, &["config", "user.email", "test@example.com"]);
            git_in(path, &["config", "user.name", "test"]);
            git_in(path, &["commit", "--allow-empty", "-m", "init"]);

            dir
        })
        .path()
}

/// A repository with a commit identity whose single commit adds `README.md`,
/// built once per test binary.
fn committed_readme_template() -> &'static Path {
    static TEMPLATE: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();

    TEMPLATE
        .get_or_init(|| {
            let dir = tempdir().unwrap();
            let path = dir.path();

            init_quiescent_repo(path, &[]);
            git_in(path, &["config", "user.email", "test@example.com"]);
            git_in(path, &["config", "user.name", "Test User"]);
            fs::write(path.join("README.md"), "# Test").unwrap();
            git_in(path, &["add", "."]);
            git_in(path, &["commit", "-m", "Initial commit"]);

            dir
        })
        .path()
}

/// Turns `path` into a git repository whose only commit adds `README.md`, with a
/// usable commit identity. Copies a template rather than spawning the five git
/// processes this used to take.
pub fn setup_test_repo_with_readme(path: &Path) {
    copy_git_dir(committed_readme_template(), path);
    // The committed file has to be present for the worktree to be clean.
    fs::write(path.join("README.md"), "# Test").unwrap();
}

/// Turns `path` into a git repository with an initial empty commit and a usable
/// commit identity, leaving any files already there untracked.
pub fn setup_test_repo(path: &Path) {
    copy_git_dir(empty_commit_template(), path);
}

mod when_running_orchestrator_integration_scenarios {
    use super::*;

    #[tokio::test]
    async fn should_run_governor_pulse_integration_successfully() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);
        setup_test_repo(&path);
        setup_test_specs_and_blueprints(&path);

        let reg_dir = path.join("forge/registry");
        let bp_dir = reg_dir.join("specifications/S0001/blueprints/B001");
        fs::create_dir_all(bp_dir.join("tasks")).unwrap();

        let manifest = r#"{
            "project":"T",
            "version":"1.0.0",
            "specifications":[
                {
                    "id":"S0001",
                    "title":"S1",
                    "blueprints": [
                        { "id": "B001", "title": "B1" }
                    ]
                }
            ]
        }"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();
        let task_path = bp_dir.join("tasks/T01.md");
        let task = Task {
            id: "T01".into(),
            blueprint: "B001".into(),
            specification: "S0001".into(),
            description: Some("Test task".into()),
            ..Default::default()
        };
        registry::write_task(&task_path, &task, None).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let reader = std::io::Cursor::new(b"y\n");
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let executor = MockExecutor::new(true).with_auto_pulse(true);
        let result =
            run_with_writer_inner(&executor, path.clone(), &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_process_proposed_task_successfully() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);
        setup_test_repo(&path);
        setup_test_specs_and_blueprints(&path);

        let reg_dir = path.join("forge/registry");
        let bp_dir = reg_dir.join("specifications/S0001/blueprints/B001");
        fs::create_dir_all(bp_dir.join("tasks")).unwrap();

        let manifest = r#"{
            "project":"T",
            "version":"1.0.0",
            "specifications":[
                {
                    "id":"S0001",
                    "title":"S1",
                    "blueprints":[
                        {
                            "id":"B001",
                            "title":"B1",
                            "tasks":[{"id":"T01","title":"T1","status":"PROPOSED"}]
                        }
                    ]
                }
            ]
        }"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        let task_path = bp_dir.join("tasks/T01.md");
        let task = Task {
            id: "T01".into(),
            blueprint: "B001".into(),
            specification: "S0001".into(),
            title: "Test Task".into(),
            description: Some("Test task".into()),
            ears_requirements: vec!["Requirement 1".into()],
            ..Default::default()
        };
        registry::write_task(&task_path, &task, None).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let reader = std::io::Cursor::new(b"y\n");
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let executor = MockExecutor::new(true).with_auto_pulse(true);
        let result =
            run_with_writer_inner(&executor, path.clone(), &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_ok());

        let updated = registry::read_task(&bp_dir.join("tasks/T01.md")).unwrap();
        assert_eq!(updated.status, TaskStatus::Completed);
    }

    #[tokio::test]
    async fn should_process_review_task_successfully() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);
        setup_test_repo(&path);
        setup_test_specs_and_blueprints(&path);

        let reg_dir = path.join("forge/registry");
        let bp_dir = reg_dir.join("specifications/S0001/blueprints/B001");
        fs::create_dir_all(bp_dir.join("tasks")).unwrap();

        let manifest = r#"{
            "project":"T",
            "version":"1.0.0",
            "specifications":[
                {
                    "id":"S0001",
                    "title":"S1",
                    "blueprints":[
                        {
                            "id":"B001",
                            "title":"B1",
                            "tasks":[{"id":"T01","title":"T1"}]
                        }
                    ]
                }
            ]
        }"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        let task_path = bp_dir.join("tasks/T01.md");
        let task = Task {
            id: "T01".into(),
            blueprint: "B001".into(),
            specification: "S0001".into(),
            description: Some("Test task".into()),
            ..Default::default()
        };
        registry::write_task(&task_path, &task, None).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let reader = std::io::Cursor::new(b"y\n"); // Chief approves
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let executor = MockExecutor::new(true).with_auto_pulse(true);
        let result =
            run_with_writer_inner(&executor, path.clone(), &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_handle_dead_letter_escalation_successfully() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);
        setup_test_repo(&path);
        setup_test_specs_and_blueprints(&path);

        let reg_dir = path.join("forge/registry");
        let bp_dir = reg_dir.join("specifications/S0001/blueprints/B001");
        fs::create_dir_all(bp_dir.join("tasks")).unwrap();

        let manifest = r#"{
            "project":"T",
            "version":"1.0.0",
            "specifications":[
                {
                    "id":"S0001",
                    "title":"S1",
                    "blueprints":[
                        {
                            "id":"B001",
                            "title":"B1",
                            "tasks":[{"id":"T01","title":"T1"}]
                        }
                    ]
                }
            ]
        }"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        let task = Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::DeadLetter,
            ..Default::default()
        };
        registry::write_task(&bp_dir.join("tasks/T01.md"), &task, None).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let reader = std::io::Cursor::new(b"y\n"); // Accept escalation
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let executor = MockExecutor::new(true).with_auto_pulse(true);
        let result =
            run_with_writer_inner(&executor, path.clone(), &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_shutdown_immediately_on_shutdown_signal() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let mut buffer: Vec<u8> = Vec::new();
        let reader = std::io::Cursor::new(b"");
        let (tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let _ = tx.send(true); // Immediate shutdown

        let executor = MockExecutor::new(true);
        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_ok());
        assert!(String::from_utf8_lossy(&buffer).contains("Shutdown requested"));
    }
}

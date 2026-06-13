use crate::commands::work::orchestrator::run_with_writer_inner;
use crate::commands::work::worker::RealExecutor;
use crate::commands::work::worker::tests::setup_mock_agy;
use forge_core::registry::{self, Task, TaskStatus};
use forge_core::test_utils::SERIAL_TEST;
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

    setup_mock_agy(path, 0);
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

pub fn setup_test_repo(path: &Path) {
    Command::new("git")
        .arg("init")
        .current_dir(path)
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["config", "user.email", "test@example.com"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["config", "user.name", "test"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["commit", "--allow-empty", "-m", "init"])
        .output()
        .unwrap();
}

mod when_running_orchestrator_integration_scenarios {
    use super::*;

    #[tokio::test]
    async fn should_run_governor_pulse_integration_successfully() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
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
            "version":"1",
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
        let result = run_with_writer_inner(
            &RealExecutor,
            path.clone(),
            &mut buffer,
            reader,
            shutdown_rx,
        )
        .await;
        assert!(result.is_ok());

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
            std::env::remove_var("FORGE_AGY_BINARY");
        }
    }

    #[tokio::test]
    async fn should_process_proposed_task_successfully() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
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
            "version":"1",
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
        let result = run_with_writer_inner(
            &RealExecutor,
            path.clone(),
            &mut buffer,
            reader,
            shutdown_rx,
        )
        .await;
        assert!(result.is_ok());

        let updated = registry::read_task(&bp_dir.join("tasks/T01.md")).unwrap();
        assert_eq!(updated.status, TaskStatus::Completed);

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
            std::env::remove_var("FORGE_AGY_BINARY");
        }
    }

    #[tokio::test]
    async fn should_process_review_task_successfully() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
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
            "version":"1",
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
        let result = run_with_writer_inner(
            &RealExecutor,
            path.clone(),
            &mut buffer,
            reader,
            shutdown_rx,
        )
        .await;
        assert!(result.is_ok());

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
            std::env::remove_var("FORGE_AGY_BINARY");
        }
    }

    #[tokio::test]
    async fn should_handle_dead_letter_escalation_successfully() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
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
            "version":"1",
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
        let result = run_with_writer_inner(
            &RealExecutor,
            path.clone(),
            &mut buffer,
            reader,
            shutdown_rx,
        )
        .await;
        assert!(result.is_ok());

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
            std::env::remove_var("FORGE_AGY_BINARY");
        }
    }

    #[tokio::test]
    async fn should_fallback_to_gemini_when_agy_is_unavailable() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // Explicitly setup ONLY gemini
        let agent_dir = path.join("forge/assets/agents");
        fs::create_dir_all(&agent_dir).unwrap();
        fs::create_dir_all(path.join("forge/_runtime")).unwrap();
        fs::write(path.join("forge/_runtime/furnace.lock"), "1234").unwrap();

        let agent_md = "# AGENT: TEST\nforge/protocol.md";
        fs::write(agent_dir.join("foreman.md"), agent_md).unwrap();
        fs::write(agent_dir.join("smith.md"), agent_md).unwrap();
        fs::write(agent_dir.join("chief.md"), agent_md).unwrap();
        fs::write(agent_dir.join("planner.md"), agent_md).unwrap();

        // Use setup_mock_gemini (import it back)
        crate::commands::work::worker::tests::setup_mock_gemini(&path, 0);

        // Ensure agy is NOT in path or env
        unsafe {
            std::env::remove_var("FORGE_AGY_BINARY");
        }

        setup_test_repo(&path);
        setup_test_specs_and_blueprints(&path);

        let reg_dir = path.join("forge/registry");
        let bp_dir = reg_dir.join("specifications/S0001/blueprints/B001");
        fs::create_dir_all(bp_dir.join("tasks")).unwrap();

        let manifest = r#"{
            "project":"T",
            "version":"1",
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
            ..Default::default()
        };
        registry::write_task(&task_path, &task, None).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let reader = std::io::Cursor::new(b"y\n");
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let result = run_with_writer_inner(
            &RealExecutor,
            path.clone(),
            &mut buffer,
            reader,
            shutdown_rx,
        )
        .await;
        assert!(result.is_ok());

        let updated = registry::read_task(&bp_dir.join("tasks/T01.md")).unwrap();
        assert_eq!(updated.status, TaskStatus::Completed);

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
            std::env::remove_var("FORGE_AGY_BINARY");
        }
    }

    #[tokio::test]
    async fn should_shutdown_immediately_on_shutdown_signal() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let mut buffer: Vec<u8> = Vec::new();
        let reader = std::io::Cursor::new(b"");
        let (tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let _ = tx.send(true); // Immediate shutdown

        let result =
            run_with_writer_inner(&RealExecutor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_ok());
        assert!(String::from_utf8_lossy(&buffer).contains("Shutdown requested"));
    }
}

use super::*;
use crate::commands::work::worker::process_ready_task;
use forge_core::registry::{AgentRole, Finding, PulseContext, TaskPulse};
use tempfile::tempdir;

#[tokio::test]
async fn test_process_ready_task_basic() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let task_path = b_dir.join(format!("{}.json", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    let ws_task_dir = ws_path.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&ws_task_dir).unwrap();
    let mut ws_task = task.clone();
    ws_task.status = TaskStatus::Completed;
    fs::write(
        ws_task_dir.join(format!("{}.json", task_id)),
        serde_json::to_string(&ws_task).unwrap(),
    )
    .unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res: anyhow::Result<()> = process_ready_task(
        path.clone(),
        task,
        task_path,
        path.join("manifest.json"), // placeholder
        Some(spec_dir.join(format!("blueprints/{}/blueprint.md", bp_id))),
        Some(spec_path),
        None,
        tx,
        50,
        false,
    )
    .await;
    assert!(res.is_ok(), "Result error: {:?}", res.err());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_logical_impossibility_dead_letter() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let task_path = b_dir.join(format!("{}.json", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    let ws_task_dir = ws_path.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&ws_task_dir).unwrap();
    fs::write(
        ws_task_dir.join(format!("{}.json", task_id)),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();

    // Set trigger file for mock script
    fs::write(ws_path.join("MOCK_LOGICALLY_IMPOSSIBLE"), "").unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res: anyhow::Result<()> = process_ready_task(
        path.clone(),
        task,
        task_path.clone(),
        path.join("manifest.json"),
        Some(spec_dir.join(format!("blueprints/{}/blueprint.md", bp_id))),
        Some(spec_path),
        None,
        tx,
        50,
        false,
    )
    .await;
    assert!(res.is_ok());

    let updated: Task = serde_json::from_str(&fs::read_to_string(task_path).unwrap()).unwrap();
    assert_eq!(updated.status, TaskStatus::DeadLetter);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_incomplete_bail() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let task_path = b_dir.join(format!("{}.json", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    let ws_task_dir = ws_path.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&ws_task_dir).unwrap();
    fs::write(
        ws_task_dir.join(format!("{}.json", task_id)),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();

    // Set trigger file for mock script to fail baton pass
    fs::write(ws_path.join("MOCK_BATON_FAIL"), "").unwrap();

    // Mock gemini
    setup_mock_gemini(&path, 0);

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let res: anyhow::Result<()> = process_ready_task(
        path.clone(),
        task.clone(),
        task_path.clone(),
        path.join("manifest.json"),
        Some(spec_dir.join(format!("blueprints/{}/blueprint.md", bp_id))),
        Some(spec_path.clone()),
        None,
        tx.clone(),
        50,
        false,
    )
    .await;
    assert!(res.is_ok());

    let mut found_bail = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("remained IN_PROGRESS") || msg.contains("baton was not passed") {
            found_bail = true;
        }
    }
    assert!(
        found_bail,
        "Did not find 'remained IN_PROGRESS' or 'baton was not passed' error in pulse messages"
    );

    unsafe {
        std::env::remove_var("FORGE_SILENCE_TIMEOUT_SECONDS");
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

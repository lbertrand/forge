use super::*;

#[tokio::test]
async fn test_sync_status_from_workspace() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("ws");
    let reg = root.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(ws.join("forge/registry/blueprints/B1/tasks")).unwrap();
    fs::create_dir_all(&reg).unwrap();

    let task_path = reg.join("T1.json");
    let mut task = Task {
        id: "T1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    task.status = TaskStatus::Completed;
    fs::write(
        ws.join("forge/registry/blueprints/B1/tasks/T1.json"),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();

    let res = sync_status_from_workspace(root, &ws, &task_path);
    assert!(res.is_ok());

    let synced: Task = serde_json::from_str(&fs::read_to_string(task_path).unwrap()).unwrap();
    assert_eq!(synced.status, TaskStatus::Completed);
}

#[tokio::test]
async fn test_sync_status_from_workspace_basic() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let ws_path = path.join("ws/forge/registry/blueprints/B1/tasks");
    let reg_path = path.join("reg/forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws_path).unwrap();
    fs::create_dir_all(&reg_path).unwrap();

    let task = Task {
        id: "T1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    let reg_file = reg_path.join("T1.json");
    fs::write(&reg_file, serde_json::to_string(&task).unwrap()).unwrap();

    let mut ws_task = task.clone();
    ws_task.status = TaskStatus::Completed;
    fs::write(
        ws_path.join("T1.json"),
        serde_json::to_string(&ws_task).unwrap(),
    )
    .unwrap();

    let res = sync_status_from_workspace(&path.join("reg"), &path.join("ws"), &reg_file);
    assert!(res.is_ok());

    let synced: Task = serde_json::from_str(&fs::read_to_string(reg_file).unwrap()).unwrap();
    assert_eq!(synced.status, TaskStatus::Completed);
}

#[tokio::test]
async fn test_sync_status_from_workspace_missing_file() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path();
    let reg_file = path.join("T1.json");
    // Should return Err if file missing
    assert!(sync_status_from_workspace(path, path, &reg_file).is_err());
}

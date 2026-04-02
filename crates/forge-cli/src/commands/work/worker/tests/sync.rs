use super::*;
use forge_core::registry;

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
async fn test_sync_status_comprehensive() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("ws");

    // 1. Setup Task in Registry
    let reg_dir = root.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&reg_dir).unwrap();
    let task_path = reg_dir.join("T1.json");
    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    registry::write_task(&task_path, &task).unwrap();

    // 2. Setup Task and Pulse in Workspace
    let ws_reg_dir = ws.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws_reg_dir).unwrap();
    let mut ws_task = task.clone();
    ws_task.status = TaskStatus::Completed;
    registry::write_task(&ws_reg_dir.join("T1.json"), &ws_task).unwrap();

    let ws_pulse_dir = ws.join("forge/.runtime/pulses");
    fs::create_dir_all(&ws_pulse_dir).unwrap();
    let mut pulse = registry::TaskPulse::default();
    pulse.findings.push(registry::Finding {
        agent: "smith".to_string(),
        verdict: "PASS".to_string(),
        details: "all good".to_string(),
        ..Default::default()
    });
    pulse.review = Some(registry::ReviewPackage {
        summary: "excellent".to_string(),
        verdict: "PASS".to_string(),
        ..Default::default()
    });
    pulse.write(&ws, "T1").unwrap();

    // 3. Setup Audit Log in Workspace
    let ws_audit_dir = ws.join("forge/.runtime/audit");
    fs::create_dir_all(&ws_audit_dir).unwrap();
    fs::write(ws_audit_dir.join("audit.log"), "audit entry\n").unwrap();

    // 4. Setup Crisis Dashboard in Workspace
    let ws_crisis_dir = ws.join("forge/.runtime/crisis");
    fs::create_dir_all(&ws_crisis_dir).unwrap();
    fs::write(ws_crisis_dir.join("T1.md"), "# CRISIS").unwrap();

    // 5. Sync
    let res = sync_status_from_workspace(root, &ws, &task_path);
    assert!(res.is_ok());

    // 6. Verify Task
    let synced: Task = registry::read_task(&task_path).unwrap();
    assert_eq!(synced.status, TaskStatus::Completed);
    assert_eq!(synced.findings.len(), 1);
    assert_eq!(synced.review.unwrap().summary, "excellent");

    // 7. Verify Pulse
    let project_pulse_path = root.join("forge/.runtime/pulses/T1.toon");
    assert!(project_pulse_path.exists());

    // 8. Verify Audit Log
    let project_audit_path = root.join("forge/.runtime/audit/audit.log");
    assert!(project_audit_path.exists());
    assert_eq!(
        fs::read_to_string(project_audit_path).unwrap(),
        "audit entry\n"
    );

    // 9. Verify Crisis Dashboard
    let project_crisis_path = root.join("forge/.runtime/crisis/T1.md");
    assert!(project_crisis_path.exists());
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

#[tokio::test]
async fn test_sync_status_from_workspace_with_toon() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("ws");

    // 1. Setup Task in Registry (TOON)
    let reg_dir = root.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&reg_dir).unwrap();
    let task_path = reg_dir.join("T1.toon");
    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    registry::write_task(&task_path, &task).unwrap();

    // 2. Setup Task and Pulse in Workspace (TOON)
    let ws_reg_dir = ws.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws_reg_dir).unwrap();
    let mut ws_task = task.clone();
    ws_task.status = TaskStatus::Completed;
    registry::write_task(&ws_reg_dir.join("T1.toon"), &ws_task).unwrap();

    let ws_pulse_dir = ws.join("forge/.runtime/pulses");
    fs::create_dir_all(&ws_pulse_dir).unwrap();
    let mut pulse = registry::TaskPulse::default();
    pulse.findings.push(registry::Finding {
        agent: "smith".to_string(),
        verdict: "PASS".to_string(),
        details: "all good toon".to_string(),
        ..Default::default()
    });
    // Explicitly write as TOON
    let toon_content = toon_format::encode_default(&pulse).unwrap();
    fs::write(ws_pulse_dir.join("T1.toon"), toon_content).unwrap();

    // 3. Setup Audit Log in Workspace
    let ws_audit_dir = ws.join("forge/.runtime/audit");
    fs::create_dir_all(&ws_audit_dir).unwrap();
    fs::write(ws_audit_dir.join("audit.log"), "audit entry toon\n").unwrap();

    // 4. Setup Crisis Dashboard in Workspace
    let ws_crisis_dir = ws.join("forge/.runtime/crisis");
    fs::create_dir_all(&ws_crisis_dir).unwrap();
    fs::write(ws_crisis_dir.join("T1.md"), "# CRISIS TOON").unwrap();

    // 5. Sync
    let res = sync_status_from_workspace(root, &ws, &task_path);
    assert!(res.is_ok());

    // 6. Verify Task
    let synced: Task = registry::read_task(&task_path).unwrap();
    assert_eq!(synced.status, TaskStatus::Completed);
    assert_eq!(synced.findings.len(), 1);
    assert_eq!(synced.findings[0].details, "all good toon");

    // 7. Verify Pulse (should have been written to project root)
    let project_pulse_path = root.join("forge/.runtime/pulses/T1.toon");
    assert!(project_pulse_path.exists());

    // 8. Verify Audit Log
    let project_audit_path = root.join("forge/.runtime/audit/audit.log");
    assert!(project_audit_path.exists());
    assert_eq!(
        fs::read_to_string(project_audit_path).unwrap(),
        "audit entry toon\n"
    );

    // 9. Verify Crisis Dashboard
    let project_crisis_path = root.join("forge/.runtime/crisis/T1.md");
    assert!(project_crisis_path.exists());
}

#[tokio::test]
async fn test_sync_status_promotions() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("ws");

    // 1. Setup Task in Registry as READY
    let reg_dir = root.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&reg_dir).unwrap();
    let task_path = reg_dir.join("T1.json");
    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    registry::write_task(&task_path, &task).unwrap();

    // 2. Setup Task and Pulse in Workspace (Pulse says IMPLEMENTATION)
    let ws_reg_dir = ws.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws_reg_dir).unwrap();
    registry::write_task(&ws_reg_dir.join("T1.json"), &task).unwrap();

    let ws_pulse_dir = ws.join("forge/.runtime/pulses");
    fs::create_dir_all(&ws_pulse_dir).unwrap();
    let mut pulse = registry::TaskPulse::default();
    let context = registry::PulseContext {
        current_phase: "IMPLEMENTATION".to_string(),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&ws, "T1").unwrap();

    // 3. Sync - should promote READY -> IN_PROGRESS
    sync_status_from_workspace(root, &ws, &task_path).unwrap();
    let synced: Task = registry::read_task(&task_path).unwrap();
    assert_eq!(synced.status, TaskStatus::InProgress);

    // 4. Test REVIEW promotion
    let mut pulse = registry::TaskPulse::default();
    let context = registry::PulseContext {
        current_phase: "REVIEW".to_string(),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&ws, "T1").unwrap();

    sync_status_from_workspace(root, &ws, &task_path).unwrap();
    let synced: Task = registry::read_task(&task_path).unwrap();
    assert_eq!(synced.status, TaskStatus::Review);

    // 5. Test APPROVED preservation (main registry ahead of workspace)
    let mut task = synced.clone();
    task.status = TaskStatus::Approved;
    registry::write_task(&task_path, &task).unwrap(); // Main registry is now APPROVED

    sync_status_from_workspace(root, &ws, &task_path).unwrap();
    let synced: Task = registry::read_task(&task_path).unwrap();
    assert_eq!(synced.status, TaskStatus::Approved);

    // 6. Test PROPOSED promotion
    let mut task = synced.clone();
    task.status = TaskStatus::Review;
    registry::write_task(&task_path, &task).unwrap();

    let mut pulse = registry::TaskPulse::default();
    let context = registry::PulseContext {
        current_phase: "PROPOSED".to_string(),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&ws, "T1").unwrap();

    sync_status_from_workspace(root, &ws, &task_path).unwrap();
    let synced: Task = registry::read_task(&task_path).unwrap();
    assert_eq!(synced.status, TaskStatus::Proposed);

    // 7. Test PROPOSED preservation
    let mut task = synced.clone();
    task.status = TaskStatus::Proposed;
    registry::write_task(&task_path, &task).unwrap();

    // Pulse says REVIEW, but main is PROPOSED
    let mut pulse = registry::TaskPulse::default();
    let context = registry::PulseContext {
        current_phase: "REVIEW".to_string(),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&ws, "T1").unwrap();

    sync_status_from_workspace(root, &ws, &task_path).unwrap();
    let synced: Task = registry::read_task(&task_path).unwrap();
    assert_eq!(synced.status, TaskStatus::Proposed);
}

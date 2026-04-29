use crate::commands::work::worker::TaskPulsePaths;
use crate::commands::work::worker::WorkerResult;
use crate::commands::work::worker::proposed::process_proposed_task_inner;
use forge_core::registry::{TaskPulse, TaskStatus};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_process_proposed_task_interactive_approve() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = "S0001-B001-T01";

    let task_dir = root
        .join("forge/registry/specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id)
        .join("tasks");
    fs::create_dir_all(&task_dir).unwrap();

    let task_path = task_dir.join(format!("{}.json", task_id));
    let task_json = serde_json::json!({
        "id": task_id,
        "blueprint": bp_id,
        "specification": spec_id,
        "title": "Test Task",
        "status": "PROPOSED",
        "description": "Test task",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": ["Requirement 1"]
    });
    fs::write(&task_path, serde_json::to_string(&task_json).unwrap()).unwrap();

    let workspace_path = root.join("forge/.runtime/workspaces").join(global_id);
    fs::create_dir_all(&workspace_path).unwrap();

    let mut pulse = TaskPulse::default();
    pulse.context = Some(forge_core::registry::pulse::PulseContext {
        phase: forge_core::pure::task_machine::PulsePhase::Proposed,
        ..Default::default()
    });
    pulse.write(&root, global_id).unwrap();

    let paths = TaskPulsePaths {
        cwd: &root,
        task_id,
        global_id,
        task_path: &task_path,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
        workspace_path: &workspace_path,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();

    let mut writer = Vec::new();
    let reader = std::io::Cursor::new("y\n");
    let res = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();
    assert_eq!(res, WorkerResult::Success);

    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::Approved);
}

#[tokio::test]
async fn test_process_proposed_task_interactive_reject() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = "S0001-B001-T01";

    let task_dir = root
        .join("forge/registry/specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id)
        .join("tasks");
    fs::create_dir_all(&task_dir).unwrap();

    let task_path = task_dir.join(format!("{}.json", task_id));
    let task_json = serde_json::json!({
        "id": task_id,
        "blueprint": bp_id,
        "specification": spec_id,
        "title": "Test Task",
        "status": "PROPOSED",
        "description": "Test task",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": ["Requirement 1"]
    });
    fs::write(&task_path, serde_json::to_string(&task_json).unwrap()).unwrap();

    let workspace_path = root.join("forge/.runtime/workspaces").join(global_id);
    fs::create_dir_all(&workspace_path).unwrap();

    let mut pulse = TaskPulse::default();
    pulse.context = Some(forge_core::registry::pulse::PulseContext {
        phase: forge_core::pure::task_machine::PulsePhase::Proposed,
        ..Default::default()
    });
    pulse.write(&root, global_id).unwrap();

    let paths = TaskPulsePaths {
        cwd: &root,
        task_id,
        global_id,
        task_path: &task_path,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
        workspace_path: &workspace_path,
    };

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

    let mut writer = Vec::new();
    let reader = std::io::Cursor::new("r\nPlease rework this section.\n");
    let res = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();
    assert_eq!(res, WorkerResult::Success);

    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::Ready);

    let findings = TaskPulse::read_findings(&root, global_id).unwrap();
    assert!(findings.iter().any(|f| f.details.contains("Please rework")));

    let msg = rx.recv().await.unwrap();
    assert!(msg.contains("Task REJECTED by Director (Rework #1)."));
}

#[tokio::test]
async fn test_process_proposed_task_strategic_rework_loop_stuck() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = "S0001-B001-T01";

    let task_dir = root
        .join("forge/registry/specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id)
        .join("tasks");
    fs::create_dir_all(&task_dir).unwrap();

    let task_path = task_dir.join(format!("{}.json", task_id));
    let task_json = serde_json::json!({
        "id": task_id,
        "blueprint": bp_id,
        "specification": spec_id,
        "title": "Test Task",
        "status": "PROPOSED",
        "description": "Test task",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": ["Requirement 1"]
    });
    fs::write(&task_path, serde_json::to_string(&task_json).unwrap()).unwrap();

    let workspace_path = root.join("forge/.runtime/workspaces").join(global_id);
    fs::create_dir_all(&workspace_path).unwrap();

    let mut pulse = TaskPulse::default();
    pulse.context = Some(forge_core::registry::pulse::PulseContext {
        phase: forge_core::pure::task_machine::PulsePhase::Proposed,
        ..Default::default()
    });
    pulse.write(&root, global_id).unwrap();

    let paths = TaskPulsePaths {
        cwd: &root,
        task_id,
        global_id,
        task_path: &task_path,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
        workspace_path: &workspace_path,
    };

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

    // Rework #1
    {
        let reader = std::io::Cursor::new("r\nRework 1\n");
        let mut writer = Vec::new();
        process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();

        let updated_task = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Ready);
        let _ = rx.recv().await;
    }

    // Rework #2
    {
        // Reset status to Proposed in BOTH pulse and file to avoid mismatch
        let mut pulse = TaskPulse::read(&root, global_id).unwrap();
        let mut context = pulse.context.unwrap_or_default();
        context.status = Some(TaskStatus::Proposed);
        pulse.context = Some(context);
        pulse.write(&root, global_id).unwrap();

        let mut task = forge_core::registry::read_task(&task_path).unwrap();
        task.status = TaskStatus::Proposed;
        fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

        let reader = std::io::Cursor::new("r\nRework 2\n");
        let mut writer = Vec::new();
        process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();

        let updated_task = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Ready);
        let _ = rx.recv().await;
    }

    // Rework #3 -> STUCK
    {
        // Reset status to Proposed in BOTH pulse and file
        let mut pulse = TaskPulse::read(&root, global_id).unwrap();
        let mut context = pulse.context.unwrap_or_default();
        context.status = Some(TaskStatus::Proposed);
        pulse.context = Some(context);
        pulse.write(&root, global_id).unwrap();

        let mut task = forge_core::registry::read_task(&task_path).unwrap();
        task.status = TaskStatus::Proposed;
        fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

        let reader = std::io::Cursor::new("r\nRework 3\n");
        let mut writer = Vec::new();
        process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();

        let updated_task = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Stuck);

        let msg = rx.recv().await.unwrap();
        assert!(msg.contains("Task REJECTED by Director (Rework #3)."));
    }
}

#[tokio::test]
async fn test_process_proposed_task_interactive_reject_empty_feedback() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = "S0001-B001-T01";

    let task_dir = root
        .join("forge/registry/specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id)
        .join("tasks");
    fs::create_dir_all(&task_dir).unwrap();

    let task_path = task_dir.join(format!("{}.json", task_id));
    let task_json = serde_json::json!({
        "id": task_id,
        "blueprint": bp_id,
        "specification": spec_id,
        "title": "Test Task",
        "status": "PROPOSED",
        "description": "Test task",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": ["Requirement 1"]
    });
    fs::write(&task_path, serde_json::to_string(&task_json).unwrap()).unwrap();

    let workspace_path = root.join("forge/.runtime/workspaces").join(global_id);
    fs::create_dir_all(&workspace_path).unwrap();

    let mut pulse = TaskPulse::default();
    pulse.context = Some(forge_core::registry::pulse::PulseContext {
        phase: forge_core::pure::task_machine::PulsePhase::Proposed,
        ..Default::default()
    });
    pulse.write(&root, global_id).unwrap();

    let paths = TaskPulsePaths {
        cwd: &root,
        task_id,
        global_id,
        task_path: &task_path,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
        workspace_path: &workspace_path,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();

    let mut writer = Vec::new();
    let reader = std::io::Cursor::new("r\n\n");
    let res = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();
    assert_eq!(res, WorkerResult::Success);

    let findings = TaskPulse::read_findings(&root, global_id).unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f.details.contains("without specific comments"))
    );
}

#[tokio::test]
async fn test_process_proposed_task_interactive_decline() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = "S0001-B001-T01";

    let task_dir = root
        .join("forge/registry/specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id)
        .join("tasks");
    fs::create_dir_all(&task_dir).unwrap();

    let task_path = task_dir.join(format!("{}.json", task_id));
    let task_json = serde_json::json!({
        "id": task_id,
        "blueprint": bp_id,
        "specification": spec_id,
        "title": "Test Task",
        "status": "PROPOSED",
        "description": "Test task",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": ["Requirement 1"]
    });
    fs::write(&task_path, serde_json::to_string(&task_json).unwrap()).unwrap();

    let workspace_path = root.join("forge/.runtime/workspaces").join(global_id);
    fs::create_dir_all(&workspace_path).unwrap();

    let mut pulse = TaskPulse::default();
    pulse.context = Some(forge_core::registry::pulse::PulseContext {
        phase: forge_core::pure::task_machine::PulsePhase::Proposed,
        ..Default::default()
    });
    pulse.write(&root, global_id).unwrap();

    let paths = TaskPulsePaths {
        cwd: &root,
        task_id,
        global_id,
        task_path: &task_path,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
        workspace_path: &workspace_path,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();

    let mut writer = Vec::new();
    let reader = std::io::Cursor::new("n\n");
    let res = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();
    assert_eq!(res, WorkerResult::UserDeclined);
}

#[tokio::test]
async fn test_proposed_task_loop_approval() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = "S0001-B001-T01";

    let task_dir = root
        .join("forge/registry/specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id)
        .join("tasks");
    fs::create_dir_all(&task_dir).unwrap();

    let task_path = task_dir.join(format!("{}.json", task_id));
    let task_json = serde_json::json!({
        "id": task_id,
        "blueprint": bp_id,
        "specification": spec_id,
        "title": "Test Task",
        "status": "PROPOSED",
        "description": "Test task",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": ["Requirement 1"]
    });
    fs::write(&task_path, serde_json::to_string(&task_json).unwrap()).unwrap();

    let workspace_path = root.join("forge/.runtime/workspaces").join(global_id);
    fs::create_dir_all(&workspace_path).unwrap();

    let mut pulse = TaskPulse::default();
    pulse.context = Some(forge_core::registry::pulse::PulseContext {
        phase: forge_core::pure::task_machine::PulsePhase::Proposed,
        ..Default::default()
    });
    pulse.write(&root, global_id).unwrap();

    let paths = TaskPulsePaths {
        cwd: &root,
        task_id,
        global_id,
        task_path: &task_path,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
        workspace_path: &workspace_path,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();

    let mut writer = Vec::new();
    let reader = std::io::Cursor::new("\n"); // Default yes
    let res = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();
    assert_eq!(res, WorkerResult::Success);

    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::Approved);
}

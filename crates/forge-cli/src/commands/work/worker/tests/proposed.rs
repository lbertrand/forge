use crate::commands::work::worker::TaskPulsePaths;
use crate::commands::work::worker::WorkerResult;
use crate::commands::work::worker::proposed::process_proposed_task_inner;
use forge_core::registry::{Task, TaskPulse, TaskStatus};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use tempfile::tempdir;

mod when_processing_proposed_task {
    use super::*;

    macro_rules! setup_test {
        ($temp_dir:ident, $root_path:ident, $task_path:ident, $workspace_path:ident, $paths:ident, $sender:ident, $receiver:ident) => {
            let $temp_dir = tempdir().unwrap();
            let $root_path = $temp_dir.path().to_path_buf();

            let specification_id = "S0001";
            let blueprint_id = "B001";
            let task_id = "T01";
            let global_id = "S0001-B001-T01";

            let task_dir = $root_path
                .join("forge/registry/specifications")
                .join(specification_id)
                .join("blueprints")
                .join(blueprint_id)
                .join("tasks");
            fs::create_dir_all(&task_dir).unwrap();

            let $task_path = task_dir.join(format!("{}.md", task_id));
            let task = Task {
                id: task_id.to_string(),
                blueprint: blueprint_id.to_string(),
                specification: specification_id.to_string(),
                title: "Test Task".to_string(),
                description: Some("Test task".to_string()),
                ears_requirements: vec!["Requirement 1".to_string()],
                ..Default::default()
            };
            fs::write(&$task_path, task.to_markdown()).unwrap();

            let $workspace_path = $root_path.join("forge/_runtime/workspaces").join(global_id);
            fs::create_dir_all(&$workspace_path).unwrap();

            let mut pulse = TaskPulse::default();
            pulse.context = Some(forge_core::registry::pulse::PulseContext {
                phase: forge_core::pure::task_machine::PulsePhase::Proposed,
                status: Some(TaskStatus::Proposed),
                ..Default::default()
            });
            pulse.write(&$root_path, global_id).unwrap();

            let $paths = TaskPulsePaths {
                cwd: &$root_path,
                task_id,
                global_id,
                task_path: &$task_path,
                workspace_path: &$workspace_path,
            };

            let ($sender, $receiver) = tokio::sync::mpsc::unbounded_channel();
        };
    }

    #[tokio::test]
    async fn should_approve_task_when_user_inputs_yes() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        setup_test!(
            temp_dir,
            root_path,
            task_path,
            workspace_path,
            paths,
            sender,
            _receiver
        );

        let mut writer = Vec::new();
        let reader = std::io::Cursor::new("y\n");
        let result = process_proposed_task_inner(paths, &sender, &mut writer, reader).unwrap();
        assert_eq!(result, WorkerResult::Success);

        let updated_task = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Approved);
    }

    #[tokio::test]
    async fn should_reject_task_when_user_inputs_rework() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        setup_test!(
            temp_dir,
            root_path,
            task_path,
            workspace_path,
            paths,
            sender,
            receiver
        );
        let mut receiver = receiver;

        let mut writer = Vec::new();
        let reader = std::io::Cursor::new("r\nPlease rework this section.\n");
        let result = process_proposed_task_inner(paths, &sender, &mut writer, reader).unwrap();
        assert_eq!(result, WorkerResult::Success);

        let updated_task = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Ready);

        let global_id = "S0001-B001-T01";
        let findings = TaskPulse::read_findings(&root_path, global_id).unwrap();
        assert!(findings.iter().any(|f| f.details.contains("Please rework")));

        let msg = receiver.recv().await.unwrap();
        assert!(msg.contains("Task REJECTED by Director (Rework #1)."));
    }

    #[tokio::test]
    async fn should_escalate_to_stuck_after_three_reworks() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        setup_test!(
            temp_dir,
            root_path,
            task_path,
            workspace_path,
            paths,
            sender,
            receiver
        );
        let mut receiver = receiver;

        let global_id = "S0001-B001-T01";

        // Rework #1
        {
            let reader = std::io::Cursor::new("r\nRework 1\n");
            let mut writer = Vec::new();
            process_proposed_task_inner(paths, &sender, &mut writer, reader).unwrap();

            let updated_task = forge_core::registry::read_task(&task_path).unwrap();
            assert_eq!(updated_task.status, TaskStatus::Ready);
            let _ = receiver.recv().await;
        }

        // Rework #2
        {
            let mut pulse = TaskPulse::read(&root_path, global_id).unwrap();
            let mut context = pulse.context.unwrap_or_default();
            context.status = Some(TaskStatus::Proposed);
            pulse.context = Some(context);
            pulse.write(&root_path, global_id).unwrap();

            let reader = std::io::Cursor::new("r\nRework 2\n");
            let mut writer = Vec::new();
            process_proposed_task_inner(paths, &sender, &mut writer, reader).unwrap();

            let updated_task = forge_core::registry::read_task(&task_path).unwrap();
            assert_eq!(updated_task.status, TaskStatus::Ready);
            let _ = receiver.recv().await;
        }

        // Rework #3 -> STUCK
        {
            let mut pulse = TaskPulse::read(&root_path, global_id).unwrap();
            let mut context = pulse.context.unwrap_or_default();
            context.status = Some(TaskStatus::Proposed);
            pulse.context = Some(context);
            pulse.write(&root_path, global_id).unwrap();

            let reader = std::io::Cursor::new("r\nRework 3\n");
            let mut writer = Vec::new();
            process_proposed_task_inner(paths, &sender, &mut writer, reader).unwrap();

            let updated_task = forge_core::registry::read_task(&task_path).unwrap();
            assert_eq!(updated_task.status, TaskStatus::Stuck);

            let msg = receiver.recv().await.unwrap();
            assert!(msg.contains("Task REJECTED by Director (Rework #3)."));
        }
    }

    #[tokio::test]
    async fn should_accept_rework_even_with_empty_feedback() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        setup_test!(
            temp_dir,
            root_path,
            task_path,
            workspace_path,
            paths,
            sender,
            _receiver
        );

        let global_id = "S0001-B001-T01";

        let mut writer = Vec::new();
        let reader = std::io::Cursor::new("r\n\n");
        let result = process_proposed_task_inner(paths, &sender, &mut writer, reader).unwrap();
        assert_eq!(result, WorkerResult::Success);

        let findings = TaskPulse::read_findings(&root_path, global_id).unwrap();
        assert!(
            findings
                .iter()
                .any(|f| f.details.contains("without specific comments"))
        );
    }

    #[tokio::test]
    async fn should_decline_task_when_user_inputs_no() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        setup_test!(
            temp_dir,
            root_path,
            task_path,
            workspace_path,
            paths,
            sender,
            _receiver
        );

        let mut writer = Vec::new();
        let reader = std::io::Cursor::new("n\n");
        let result = process_proposed_task_inner(paths, &sender, &mut writer, reader).unwrap();
        assert_eq!(result, WorkerResult::UserDeclined);
    }

    #[tokio::test]
    async fn should_default_to_approval_when_user_inputs_empty_newline() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        setup_test!(
            temp_dir,
            root_path,
            task_path,
            workspace_path,
            paths,
            sender,
            _receiver
        );

        let mut writer = Vec::new();
        let reader = std::io::Cursor::new("\n"); // Default yes
        let result = process_proposed_task_inner(paths, &sender, &mut writer, reader).unwrap();
        assert_eq!(result, WorkerResult::Success);

        let updated_task = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Approved);
    }
}

use crate::commands::work::worker::proposed::process_proposed_task_inner;
use crate::commands::work::worker::{TaskPulsePaths, WorkerResult};
use std::io::{Cursor, Read, Write};
use tempfile::tempdir;

struct FailingWriter;
impl Write for FailingWriter {
    fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("forced write failure"))
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::Error::other("forced flush failure"))
    }
}

struct FailingReader;
impl Read for FailingReader {
    fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("forced read failure"))
    }
}

struct FlushFailingWriter;
impl Write for FlushFailingWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::Error::other("forced flush failure"))
    }
}

mod when_processing_proposed_tasks {
    use super::*;

    #[tokio::test]
    async fn should_fail_when_writer_fails_during_prompt() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let task_path = root.join("task.md");

        let paths = TaskPulsePaths {
            cwd: root,
            task_id: "T01",
            global_id: "S0001-B001-T01",
            task_path: &task_path,
            workspace_path: root,
        };

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut writer = FailingWriter;
        let reader = Cursor::new(b"y\n");

        let result = process_proposed_task_inner(paths, &tx, &mut writer, reader);
        let err = result.unwrap_err();
        assert!(err.to_string().contains("forced write failure"));
    }

    #[tokio::test]
    async fn should_fail_when_reader_fails_during_prompt() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let task_path = root.join("task.md");

        let paths = TaskPulsePaths {
            cwd: root,
            task_id: "T01",
            global_id: "S0001-B001-T01",
            task_path: &task_path,
            workspace_path: root,
        };

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut writer = Vec::new();
        let reader = FailingReader;

        let result = process_proposed_task_inner(paths, &tx, &mut writer, reader);
        let err = result.unwrap_err();
        assert!(err.to_string().contains("forced read failure"));
    }

    #[tokio::test]
    async fn should_fail_when_writer_fails_during_rework_prompt() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let task_path = root.join("task.md");

        let paths = TaskPulsePaths {
            cwd: root,
            task_id: "T01",
            global_id: "S0001-B001-T01",
            task_path: &task_path,
            workspace_path: root,
        };

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        struct ReworkFailingWriter {
            count: usize,
        }
        impl Write for ReworkFailingWriter {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.count += 1;
                if self.count > 1 {
                    Err(std::io::Error::other("rework prompt failure"))
                } else {
                    Ok(buf.len())
                }
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        let reader = Cursor::new(b"r\n");
        let mut writer = ReworkFailingWriter { count: 0 };
        let result = process_proposed_task_inner(paths, &tx, &mut writer, reader);
        let err = result.unwrap_err();
        assert!(err.to_string().contains("rework prompt failure"));
    }

    #[tokio::test]
    async fn should_decline_task_on_unknown_user_input() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let task_path = root.join("task.md");

        let paths = TaskPulsePaths {
            cwd: root,
            task_id: "T01",
            global_id: "S0001-B001-T01",
            task_path: &task_path,
            workspace_path: root,
        };

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut writer = Vec::new();
        let reader = Cursor::new(b"unknown\n");

        let result = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();

        assert_eq!(result, WorkerResult::UserDeclined);
        let msg = rx.recv().await.unwrap();
        assert!(msg.contains("User declined to approve"));
    }

    #[tokio::test]
    async fn should_succeed_on_empty_rework_feedback() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let task_path = root.join("task.md");

        let pulse_dir = root.join("forge/_runtime/tasks/S0001-B001-T01");
        std::fs::create_dir_all(&pulse_dir).unwrap();
        std::fs::write(
            pulse_dir.join("pulse.json"),
            r#"{"context":{"phase":"PROPOSED","status":"PROPOSED","rework_count":0}}"#,
        )
        .unwrap();

        let paths = TaskPulsePaths {
            cwd: root,
            task_id: "T01",
            global_id: "S0001-B001-T01",
            task_path: &task_path,
            workspace_path: root,
        };

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut writer = Vec::new();
        let reader = Cursor::new(b"r\n\n");

        std::fs::write(&task_path, "# T01\n\nStatus: Proposed").unwrap();

        let result = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();

        assert_eq!(result, WorkerResult::Success);
    }

    #[tokio::test]
    async fn should_decline_task_when_user_declines() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let task_path = root.join("task.md");

        let paths = TaskPulsePaths {
            cwd: root,
            task_id: "T01",
            global_id: "S0001-B001-T01",
            task_path: &task_path,
            workspace_path: root,
        };

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut writer = Vec::new();
        let reader = Cursor::new(b"n\n");

        let result = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();

        assert_eq!(result, WorkerResult::UserDeclined);
        let msg = rx.recv().await.unwrap();
        assert!(msg.contains("User declined to approve"));
    }

    #[tokio::test]
    async fn should_approve_task_on_empty_input_default_yes() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let registry_dir = root.join("forge/registry");
        std::fs::create_dir_all(&registry_dir).unwrap();

        let task_path = registry_dir.join("task.md");
        std::fs::write(&task_path, "# T01\n\nStatus: Proposed").unwrap();

        let pulse_dir = root.join("forge/_runtime/tasks/S0001-B001-T01");
        std::fs::create_dir_all(&pulse_dir).unwrap();
        std::fs::write(
            pulse_dir.join("pulse.json"),
            r#"{"context":{"phase":"PROPOSED","status":"PROPOSED"}}"#,
        )
        .unwrap();

        let manifest = r#"{"project":"T","version":"1.0.0","specifications":[]}"#;
        std::fs::write(registry_dir.join("manifest.json"), manifest).unwrap();

        let paths = TaskPulsePaths {
            cwd: root,
            task_id: "T01",
            global_id: "S0001-B001-T01",
            task_path: &task_path,
            workspace_path: root,
        };

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut writer = Vec::new();
        let reader = Cursor::new(b"\n");

        let result = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();

        assert_eq!(result, WorkerResult::Success);
        let msg = rx.recv().await.unwrap();
        assert!(msg.contains("Task APPROVED"));
    }

    #[tokio::test]
    async fn should_record_findings_and_reject_task_on_rework_with_feedback() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let registry_dir = root.join("forge/registry");
        std::fs::create_dir_all(&registry_dir).unwrap();

        let task_path = registry_dir.join("task.md");
        std::fs::write(&task_path, "# T01\n\nStatus: Proposed").unwrap();

        let pulse_dir = root.join("forge/_runtime/tasks/S0001-B001-T01");
        std::fs::create_dir_all(&pulse_dir).unwrap();
        std::fs::write(
            pulse_dir.join("pulse.json"),
            r#"{"context":{"phase":"PROPOSED","status":"PROPOSED","rework_count":0}}"#,
        )
        .unwrap();

        let manifest = r#"{"project":"T","version":"1.0.0","specifications":[]}"#;
        std::fs::write(registry_dir.join("manifest.json"), manifest).unwrap();

        let paths = TaskPulsePaths {
            cwd: root,
            task_id: "T01",
            global_id: "S0001-B001-T01",
            task_path: &task_path,
            workspace_path: root,
        };

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut writer = Vec::new();
        let reader = Cursor::new(b"r\nNeeds more tests\n");

        let result = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();

        assert_eq!(result, WorkerResult::Success);
        let msg = rx.recv().await.unwrap();
        assert!(msg.contains("Task REJECTED"));

        let findings =
            forge_core::registry::TaskPulse::read_findings(root, "S0001-B001-T01").unwrap();
        assert!(
            findings
                .iter()
                .any(|f| f.details.contains("Needs more tests"))
        );
    }

    #[tokio::test]
    async fn should_mark_task_stuck_when_rework_threshold_exceeded() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let registry_dir = root.join("forge/registry");
        std::fs::create_dir_all(&registry_dir).unwrap();

        let task_path = registry_dir.join("task.md");
        std::fs::write(&task_path, "# T01\n\nStatus: Proposed").unwrap();

        let pulse_dir = root.join("forge/_runtime/tasks/S0001-B001-T01");
        std::fs::create_dir_all(&pulse_dir).unwrap();
        std::fs::write(
            pulse_dir.join("pulse.json"),
            r#"{"context":{"phase":"PROPOSED","status":"PROPOSED","rework_count":2}}"#,
        )
        .unwrap();

        let manifest = r#"{"project":"T","version":"1.0.0","specifications":[]}"#;
        std::fs::write(registry_dir.join("manifest.json"), manifest).unwrap();

        let paths = TaskPulsePaths {
            cwd: root,
            task_id: "T01",
            global_id: "S0001-B001-T01",
            task_path: &task_path,
            workspace_path: root,
        };

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut writer = Vec::new();
        let reader = Cursor::new(b"r\nFailed too many times\n");

        let result = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();

        assert_eq!(result, WorkerResult::Success);

        let final_status = forge_core::registry::get_task_status(&task_path, "S0001-B001-T01");
        assert_eq!(final_status, forge_core::registry::TaskStatus::Stuck);
    }

    #[tokio::test]
    async fn should_mark_task_dead_letter_when_stuck_threshold_exceeded() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let registry_dir = root.join("forge/registry");
        std::fs::create_dir_all(&registry_dir).unwrap();

        let task_path = registry_dir.join("task.md");
        std::fs::write(&task_path, "# T01\n\nStatus: Proposed").unwrap();

        let pulse_dir = root.join("forge/_runtime/tasks/S0001-B001-T01");
        std::fs::create_dir_all(&pulse_dir).unwrap();
        std::fs::write(
            pulse_dir.join("pulse.json"),
            r#"{"context":{"phase":"PROPOSED","status":"PROPOSED","rework_count":4}}"#,
        )
        .unwrap();

        let manifest = r#"{"project":"T","version":"1.0.0","specifications":[]}"#;
        std::fs::write(registry_dir.join("manifest.json"), manifest).unwrap();

        let paths = TaskPulsePaths {
            cwd: root,
            task_id: "T01",
            global_id: "S0001-B001-T01",
            task_path: &task_path,
            workspace_path: root,
        };

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut writer = Vec::new();
        let reader = Cursor::new(b"r\nImpossible task\n");

        let result = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();

        assert_eq!(result, WorkerResult::Success);

        let final_status = forge_core::registry::get_task_status(&task_path, "S0001-B001-T01");
        assert_eq!(final_status, forge_core::registry::TaskStatus::DeadLetter);
    }

    #[tokio::test]
    async fn should_fail_when_flushing_writer_fails() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let task_path = root.join("task.md");

        let paths = TaskPulsePaths {
            cwd: root,
            task_id: "T01",
            global_id: "S0001-B001-T01",
            task_path: &task_path,
            workspace_path: root,
        };

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut writer = FlushFailingWriter;
        let reader = Cursor::new(b"y\n");

        let result = process_proposed_task_inner(paths, &tx, &mut writer, reader);
        let err = result.unwrap_err();
        assert!(err.to_string().contains("forced flush failure"));
    }

    #[tokio::test]
    async fn should_decline_task_on_immediate_eof() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let task_path = root.join("task.md");

        let paths = TaskPulsePaths {
            cwd: root,
            task_id: "T01",
            global_id: "S0001-B001-T01",
            task_path: &task_path,
            workspace_path: root,
        };

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut writer = Vec::new();
        let reader = Cursor::new(b"");

        let result = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();

        assert_eq!(result, WorkerResult::UserDeclined);
    }
}

pub mod errors;
pub mod io;
pub mod transitions;
pub mod types;

pub use self::errors::TransitionError;
pub use self::io::{
    read_task, read_task_definition, read_task_ext, write_task, write_task_definition,
};
pub use self::transitions::{
    commit_task_promotion, get_task_phase, get_task_status, get_task_status_and_phase_ext,
    get_task_status_ext, transition_task,
};
pub use self::types::Task;

#[cfg(test)]
mod tests {
    use super::transitions::transition_task;
    use crate::pure::task_machine::{AgentRole, TaskStatus};
    use tempfile::tempdir;

    mod when_transitioning_tasks {
        use super::*;

        #[test]
        fn should_clean_up_redundant_pulse_files_upon_returning_to_inactive_states() {
            let temp = tempdir().unwrap();
            let project_root = temp.path();
            // Initialize git repo to prevent leaking up to real project root
            std::process::Command::new("git")
                .arg("init")
                .current_dir(project_root)
                .output()
                .unwrap();
            let repo_root = temp.path();
            let spec_id = "S0001";
            let bp_id = "B001";
            let task_id = "T01";
            let global_id = format!("{spec_id}-{bp_id}-{task_id}");

            // Setup task file
            let task_dir = repo_root
                .join("forge/registry/specifications")
                .join(spec_id)
                .join("blueprints")
                .join(bp_id)
                .join("tasks");
            std::fs::create_dir_all(&task_dir).unwrap();
            let task_path = task_dir.join(format!("{task_id}.md"));
            let task_content = format!("# {task_id}: Title\n\n## 1. EARS REQUIREMENTS\n- req");
            std::fs::write(&task_path, task_content).unwrap();

            // Setup manifest
            let manifest_path = repo_root.join("forge/registry/manifest.json");
            std::fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
            let manifest = serde_json::json!({
                "project": "Test",
                "version": "0.1.0",
                "schema_version": 1,
                "specifications": [{
                    "id": spec_id,
                    "title": "Spec",
                    "blueprints": [{
                        "id": bp_id,
                        "title": "BP",
                        "tasks": [{
                            "id": task_id,
                            "title": "Title",
                            "status": "PENDING",
                            "ears_requirements": ["req"]
                        }]
                    }]
                }]
            });
            std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

            // 1. Transition PENDING -> READY (inactive, no transient state)
            // Should NOT create a pulse file.
            transition_task(
                &task_path,
                TaskStatus::Pending,
                TaskStatus::Ready,
                Some(AgentRole::Governor),
                Some(&global_id),
                None,
            )
            .unwrap();

            let pulse_dir = repo_root.join("forge/_runtime/tasks").join(&global_id);
            assert!(
                !pulse_dir.exists(),
                "Pulse directory should not exist for clean READY transition"
            );

            // 2. Transition READY -> IN_PROGRESS (active)
            // This will create a pulse file.
            transition_task(
                &task_path,
                TaskStatus::Ready,
                TaskStatus::InProgress,
                Some(AgentRole::Foreman),
                Some(&global_id),
                None,
            )
            .unwrap();

            assert!(
                pulse_dir.join("pulse.json").exists(),
                "Pulse file should exist for IN_PROGRESS"
            );

            // 3. Transition IN_PROGRESS -> READY (inactive again, no transient state)
            // Should CLEAN UP the pulse file and directory.
            transition_task(
                &task_path,
                TaskStatus::InProgress,
                TaskStatus::Ready,
                Some(AgentRole::Governor),
                Some(&global_id),
                None,
            )
            .unwrap();

            assert!(
                !pulse_dir.exists(),
                "Pulse directory should have been cleaned up after returning to READY"
            );
        }
    }
}

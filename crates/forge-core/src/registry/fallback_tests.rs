#[cfg(test)]
mod tests {
    use crate::pure::task_machine::TaskStatus;
    use crate::registry::task::get_task_status;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_get_task_status_fallbacks() {
        let temp = tempdir().unwrap();
        let root = temp.path();

        // Setup forge structure so find_forge_root_from works
        let forge_dir = root.join("forge");
        fs::create_dir_all(&forge_dir).unwrap();

        let task_path =
            forge_dir.join("registry/specifications/S0001/blueprints/B001/tasks/T99.json");
        fs::create_dir_all(task_path.parent().unwrap()).unwrap();

        // 1. File does not exist -> Pending
        let status = get_task_status(&task_path, "S0001-B001-T99");
        assert_eq!(
            status,
            TaskStatus::Pending,
            "Non-existent file should be PENDING"
        );

        // 2. File exists, but not in manifest or pulse -> Proposed
        fs::write(&task_path, "{}").unwrap();
        let status = get_task_status(&task_path, "S0001-B001-T99");
        assert_eq!(
            status,
            TaskStatus::Proposed,
            "Existent file not in manifest/pulse should be PROPOSED"
        );
    }
}

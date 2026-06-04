#[cfg(test)]
mod tests {
    use crate::pure::task_machine::TaskStatus;
    use crate::registry::manifest::{Manifest, TaskEntry, read_manifest, write_manifest};
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_manifest_status_computed_status_distinction() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let manifest_path = root.join("forge/registry/manifest.json");
        fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();

        let mut manifest = Manifest::default();
        manifest.project = "test".to_string();
        manifest.version = "0.1.0".to_string();

        let mut task = TaskEntry::default();
        task.id = "T1".to_string();
        task.status = TaskStatus::Ready; // Ledger status

        let mut bp = crate::registry::manifest::BlueprintEntry::default();
        bp.id = "B1".to_string();
        bp.tasks.push(task);

        let mut spec = crate::registry::manifest::SpecificationEntry::default();
        spec.id = "S1".to_string();
        spec.blueprints.push(bp);

        manifest.specifications.push(spec);

        write_manifest(&manifest_path, &manifest).unwrap();

        // Now simulate a pulse state that differs from the manifest
        let task_dir = root.join("forge/registry/specifications/S1/blueprints/B1/tasks");
        fs::create_dir_all(&task_dir).unwrap();
        let task_file = task_dir.join("T1.md");
        fs::write(&task_file, "# T1\n").unwrap();

        // Setup pulse with InProgress status
        let pulse_dir = root.join("forge/_runtime/tasks/S1-B1-T1");
        fs::create_dir_all(&pulse_dir).unwrap();
        let pulse_path = pulse_dir.join("pulse.json");
        fs::write(
            &pulse_path,
            r#"{"context": {"status": "IN_PROGRESS", "phase": "IMPLEMENTATION"}}"#,
        )
        .unwrap();

        // Read manifest - it should NOT overwrite task.status with computed_status
        let loaded = read_manifest(&manifest_path).unwrap();
        let loaded_task = &loaded.specifications[0].blueprints[0].tasks[0];

        assert_eq!(
            loaded_task.status,
            TaskStatus::Ready,
            "Manifest Ledger status should be preserved"
        );
        assert_eq!(
            loaded_task.computed_status,
            TaskStatus::InProgress,
            "Pulse Reality status should be identified"
        );
    }
}

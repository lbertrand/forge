use super::*;
use std::collections::HashMap;
use tempfile::tempdir;

proptest! {
    #[test]
    fn prop_manifest_validation_integrity(manifest in any::<Manifest>()) {
        let temp = tempdir().unwrap();
        let project_root = temp.path();
        let manifest_path = project_root.join("forge/registry/manifest.json");
        std::fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();

        // 1. Write valid manifest
        crate::registry::write_manifest(&manifest_path, &manifest).unwrap();

        // 2. Verify it exists
        assert!(manifest_path.exists());

        // 3. Read back and verify
        let read_back = crate::registry::read_manifest(&manifest_path).unwrap();
        assert_eq!(manifest.project, read_back.project);
    }

    #[test]
    fn prop_task_validation_integrity(task in any::<Task>()) {
        let temp = tempdir().unwrap();
        let project_root = temp.path();
        let task_path = project_root.join("T1.json");

        // 1. Write valid task
        crate::registry::write_task(&task_path, &task, None).unwrap();

        // 2. Read back and verify
        let read_back = crate::registry::read_task(&task_path).unwrap();
        assert_eq!(task.id, read_back.id);
    }

    #[test]
    fn prop_atomic_patch_integrity(
        task in any::<Task>(),
        new_title in "[a-zA-Z0-9 _-]*"
    ) {
        let temp = tempdir().unwrap();
        let project_root = temp.path();
        let task_path = project_root.join("T1.json");

        crate::registry::write_task(&task_path, &task, None).unwrap();

        let mut patch = HashMap::new();
        patch.insert("title".to_string(), serde_json::json!(new_title));

        crate::registry::patch_task(&task_path, patch, None).unwrap();

        let updated = crate::registry::read_task(&task_path).unwrap();
        assert_eq!(updated.title, new_title);
        // Other fields preserved
        assert_eq!(updated.id, task.id);
    }
}

use super::*;
use proptest::prelude::*;
use tempfile::tempdir;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(20))]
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
        let read_back = crate::registry::read_manifest(&manifest_path, None).unwrap();
        assert_eq!(manifest.project, read_back.project);
    }

    #[test]
    fn prop_task_validation_integrity(task in any::<Task>()) {
        let temp = tempdir().unwrap();
        let project_root = temp.path();
        let task_path = project_root.join("T1.md");

        // 1. Write valid task
        crate::registry::write_task(&task_path, &task, None).unwrap();

        // 2. Read back and verify
        let read_back = crate::registry::read_task(&task_path).unwrap();
        assert_eq!(task.id, read_back.id);
    }
}

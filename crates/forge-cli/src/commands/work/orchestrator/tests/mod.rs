pub mod branches;
pub mod error_handling;
pub mod idle;
pub mod promotion;
pub mod proposed;
pub mod pulse;
pub mod sync_check;

use forge_core::registry::{BlueprintEntry, Manifest, SpecificationEntry, TaskStatus};
use std::fs;
use std::path::Path;

pub fn setup_test_hierarchy(path: &Path) {
    let reg_dir = path.join("forge/registry");
    let spec_dir = reg_dir.join("specifications/S0001");
    let bp_dir = spec_dir.join("blueprints/B001");
    fs::create_dir_all(bp_dir.join("tasks")).unwrap();

    let manifest = Manifest {
        project: "Test".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            title: "Spec 1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                title: "B1".to_string(),
                tasks: vec![forge_core::registry::TaskEntry {
                    id: "T01".to_string(),
                    title: "T1".to_string(),
                    status: TaskStatus::Pending,
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    fs::write(spec_dir.join("specification.md"), "# S1").unwrap();
    fs::write(bp_dir.join("blueprint.md"), "# B1").unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();

    let task = forge_core::registry::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        title: "T1".to_string(),
        ..Default::default()
    };
    let task_path = bp_dir.join("tasks/T01.md");
    forge_core::registry::write_task(&task_path, &task, None).unwrap();
}

pub fn setup_furnace_lock(path: &Path) {
    let runtime_dir = path.join("forge/.runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();
}

pub mod error_handling;
pub mod idle;
pub mod promotion;
pub mod proposed;
pub mod pulse;
pub mod resilience;
pub mod stuck_escalation;
pub mod sync_check;

use std::fs;
use std::path::Path;

pub fn setup_test_hierarchy(path: &Path) {
    let reg_dir = path.join("forge/registry");
    let spec_dir = reg_dir.join("specifications/S0001");
    let bp_dir = spec_dir.join("blueprints/B001");
    let tasks_dir = bp_dir.join("tasks");
    fs::create_dir_all(&tasks_dir).unwrap();

    // Create minimal manifest with one task
    let manifest = r#"{
        "project":"T",
        "version":"1",
        "specifications":[
            {
                "id":"S0001",
                "title":"S1",
                "blueprints":[
                    {
                        "id":"B001",
                        "title":"B1",
                        "tasks":[{"id":"T01","title":"T1"}]
                    }
                ]
            }
        ]
    }"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();
    fs::write(spec_dir.join("specification.md"), "# S0001").unwrap();
    fs::write(bp_dir.join("blueprint.md"), "# B001").unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();

    // Create the task file to satisfy sync check
    let task_md = "# T01: T1\n\n## 1. EARS REQUIREMENTS\n";
    fs::write(tasks_dir.join("T01.md"), task_md).unwrap();
}

pub fn setup_furnace_lock(path: &Path) {
    let runtime_dir = path.join("forge/.runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();
}

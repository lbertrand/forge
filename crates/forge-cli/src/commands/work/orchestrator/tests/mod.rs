pub mod coordination;
pub mod corrupted_manifest;
pub mod corrupted_task;
pub mod deprecated;
pub mod deprecated_cleanup;
pub mod deprecated_warnings;
pub mod early_shutdown;
pub mod ears_warnings;
pub mod error_handling;
pub mod escalation_coverage;
pub mod extra_hardening;
pub mod final_coverage;
pub mod final_hardening;
pub mod hardening_v2;
pub mod idle;
pub mod in_flight_robustness;
pub mod mid_loop_shutdown;
pub mod missing_vision;
pub mod more_coverage;
pub mod promotion;
pub mod proposed;
pub mod public_wrapper;
pub mod pulse;
pub mod resilience;
pub mod rework;
pub mod robustness_escalation;
pub mod shutdown;
pub mod shutdown_hardening;
pub mod stuck_escalation;
pub mod sync_check;
pub mod user_declined;
pub mod writer_failures;

use std::fs;
use std::path::Path;

pub fn setup_test_agents(path: &Path) {
    let agent_dir = path.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::write(agent_dir.join("smith.md"), "# SMITH").unwrap();
    fs::write(agent_dir.join("inspector.md"), "# INSPECTOR").unwrap();
    fs::write(agent_dir.join("auditor.md"), "# AUDITOR").unwrap();
    fs::write(agent_dir.join("planner.md"), "# PLANNER").unwrap();
}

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
    let runtime_dir = path.join("forge/_runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();
}

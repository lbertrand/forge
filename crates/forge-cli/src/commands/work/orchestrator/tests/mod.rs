pub mod branches;
pub mod coverage_ext;
pub mod error_handling;
pub mod idle;
pub mod promotion;
pub mod proposed;
pub mod pulse;

use forge_core::registry::{
    BlueprintEntry, BlueprintStatus, Manifest, SpecificationEntry, TaskStatus,
};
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
            status: None,
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                title: "B1".to_string(),
                status: Some(BlueprintStatus::Approved),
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
}

pub fn setup_furnace_lock(path: &Path) {
    let runtime_dir = path.join("forge/.runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();
}

#[test]
fn test_handle_interactive_pulse() {
    use super::handle_interactive_pulse;
    let mut writer = Vec::new();
    let proposed = vec!["P1".to_string()];
    let review = vec!["RV1".to_string()];
    let ready = vec!["RD1".to_string()];

    // 1. Non-interactive
    let res = handle_interactive_pulse(
        &mut writer,
        false,
        &proposed,
        &review,
        &ready,
        &mut std::io::Cursor::new(""),
        false,
    )
    .unwrap();
    assert!(res);

    // 2. Interactive - Yes (Empty)
    let mut reader = std::io::Cursor::new("\n");
    let res = handle_interactive_pulse(
        &mut writer,
        true,
        &proposed,
        &review,
        &ready,
        &mut reader,
        false,
    )
    .unwrap();
    assert!(res);

    // 3. Interactive - Yes (y)
    let mut reader = std::io::Cursor::new("y\n");
    let res = handle_interactive_pulse(
        &mut writer,
        true,
        &proposed,
        &review,
        &ready,
        &mut reader,
        false,
    )
    .unwrap();
    assert!(res);

    // 4. Interactive - No (n)
    let mut reader = std::io::Cursor::new("n\n");
    let res = handle_interactive_pulse(
        &mut writer,
        true,
        &proposed,
        &review,
        &ready,
        &mut reader,
        false,
    )
    .unwrap();
    assert!(!res);

    // 5. Force Yes
    let res = handle_interactive_pulse(
        &mut writer,
        true,
        &proposed,
        &review,
        &ready,
        &mut std::io::Cursor::new("n\n"),
        true,
    )
    .unwrap();
    assert!(res);
}

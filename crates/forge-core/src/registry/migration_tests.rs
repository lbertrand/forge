use crate::registry::task::{read_task, write_task};
use std::path::PathBuf;
use walkdir::WalkDir;

#[test]
#[ignore] // Run manually with cargo test -- --ignored
fn migrate_all_tasks() {
    let forge_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();

    let specs_dir = forge_root.join("forge/registry/specifications");

    let mut count = 0;
    for entry in WalkDir::new(&specs_dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("json"))
        .filter(|e| {
            e.path()
                .parent()
                .map(|p| p.ends_with("tasks"))
                .unwrap_or(false)
        })
    {
        let json_path = entry.path();

        let task = read_task(json_path).expect("Failed to read task");
        println!(
            "Migrating {} (Spec: {}, BP: {})",
            task.id, task.specification, task.blueprint
        );

        let md_path = json_path.with_extension("md");

        let global_id = format!("{}-{}-{}", task.specification, task.blueprint, task.id);
        write_task(&md_path, &task, Some(&global_id)).expect("Failed to write task");

        std::fs::remove_file(json_path).expect("Failed to remove legacy JSON");
        count += 1;
    }
    println!("Migrated {} tasks", count);
}

use forge_core::industrial::merge::IndustrialMergeService;
use forge_core::pure::task_machine::TaskStatus;
use forge_core::registry::{self, BlueprintEntry, Manifest, SpecificationEntry, Task, TaskEntry};
use forge_core::sandbox::Sandbox;
use std::fs;

#[test]
fn test_industrial_merge_success_path() {
    let sandbox_inst = Sandbox::new();
    let _guard = sandbox_inst.setup_all("TestProject").unwrap();
    let root = sandbox_inst.path();

    let global_id = "S0001-B001-T01";
    let task_path = root.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");

    // 1. Setup Approved Task in Main
    let task = Task {
        id: "T01".to_string(),
        title: "Test Task".to_string(),
        status: TaskStatus::Approved,
        ears_requirements: vec!["The system SHALL do X".to_string()],
        ..Default::default()
    };
    fs::create_dir_all(task_path.parent().unwrap()).unwrap();
    registry::write_task(&task_path, &task, None).unwrap();

    let manifest = Manifest {
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                tasks: vec![TaskEntry {
                    id: "T01".to_string(),
                    status: TaskStatus::Approved,
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    fs::write(
        root.join("forge/registry/manifest.json"),
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .unwrap();

    // Commit these to main so the branch can start from here and manifest remains correct in main
    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["add", "."])
        .output()
        .unwrap();
    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["commit", "-m", "setup task in main"])
        .output()
        .unwrap();

    // 2. Setup Task Branch
    let branch_name = format!("task/{global_id}");
    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["checkout", "-b", &branch_name])
        .output()
        .unwrap();

    fs::write(root.join("test_file.txt"), "content").unwrap();
    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["add", "test_file.txt"])
        .output()
        .unwrap();
    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["commit", "-m", "feature: add test file"])
        .output()
        .unwrap();
    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["checkout", "main"])
        .output()
        .unwrap();

    // 4. Perform Industrial Merge
    let service = IndustrialMergeService::new(root.clone());
    service
        .perform_industrial_merge(global_id)
        .expect("Merge should succeed");

    // 5. Verify Outcomes
    // Status transitioned
    let updated_task = registry::read_task(&task_path).unwrap();
    assert_eq!(updated_task.status, TaskStatus::Completed);

    // Branch deleted
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["branch"])
        .output()
        .unwrap();
    let branches = String::from_utf8_lossy(&output.stdout);
    assert!(!branches.contains(&branch_name));

    // File merged into main
    assert!(root.join("test_file.txt").exists());
}

#[test]
fn test_industrial_merge_dependency_block() {
    let sandbox_inst = Sandbox::new();
    let _guard = sandbox_inst.setup_all("TestProject").unwrap();
    let root = sandbox_inst.path();

    let spec_id = "S0001";
    let bp_id = "B001";
    let t1_id = "T01";
    let t2_id = "T02";
    let g1 = format!("{spec_id}-{bp_id}-{t1_id}");

    let tasks_dir = root.join(format!(
        "forge/registry/specifications/{spec_id}/blueprints/{bp_id}/tasks"
    ));
    fs::create_dir_all(&tasks_dir).unwrap();

    // T1: Approved, depends on T2
    let t1 = Task {
        id: t1_id.to_string(),
        status: TaskStatus::Approved,
        depends_on: vec![t2_id.to_string()],
        ..Default::default()
    };
    // T2: In Progress
    let t2 = Task {
        id: t2_id.to_string(),
        status: TaskStatus::InProgress,
        ..Default::default()
    };

    registry::write_task(&tasks_dir.join(format!("{t2_id}.md")), &t2, None).unwrap();
    registry::write_task(&tasks_dir.join(format!("{t1_id}.md")), &t1, None).unwrap();

    // Setup Manifest
    let manifest = Manifest {
        specifications: vec![SpecificationEntry {
            id: spec_id.to_string(),
            blueprints: vec![BlueprintEntry {
                id: bp_id.to_string(),
                tasks: vec![
                    TaskEntry {
                        id: t1_id.to_string(),
                        status: TaskStatus::Approved,
                        depends_on: vec![t2_id.to_string()],
                        ..Default::default()
                    },
                    TaskEntry {
                        id: t2_id.to_string(),
                        status: TaskStatus::InProgress,
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    fs::write(
        root.join("forge/registry/manifest.json"),
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .unwrap();

    let service = IndustrialMergeService::new(root.clone());
    let result = service.perform_industrial_merge(&g1);

    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("Dependency block"));
}

#[test]
fn test_industrial_merge_all_with_sorting() {
    let sandbox_inst = Sandbox::new();
    let _guard = sandbox_inst.setup_all("TestProject").unwrap();
    let root = sandbox_inst.path();

    let spec_id = "S0001";
    let bp_id = "B001";
    let t1_id = "T01";
    let t2_id = "T02";
    let g1 = format!("{spec_id}-{bp_id}-{t1_id}");
    let g2 = format!("{spec_id}-{bp_id}-{t2_id}");

    let tasks_dir = root.join(format!(
        "forge/registry/specifications/{spec_id}/blueprints/{bp_id}/tasks"
    ));
    fs::create_dir_all(&tasks_dir).unwrap();

    let t1 = Task {
        id: t1_id.to_string(),
        status: TaskStatus::Approved,
        depends_on: vec![t2_id.to_string()],
        ..Default::default()
    };
    let t2 = Task {
        id: t2_id.to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };

    registry::write_task(&tasks_dir.join(format!("{t2_id}.md")), &t2, None).unwrap();
    registry::write_task(&tasks_dir.join(format!("{t1_id}.md")), &t1, None).unwrap();

    let manifest = Manifest {
        specifications: vec![SpecificationEntry {
            id: spec_id.to_string(),
            blueprints: vec![BlueprintEntry {
                id: bp_id.to_string(),
                tasks: vec![
                    TaskEntry {
                        id: t1_id.to_string(),
                        status: TaskStatus::Approved,
                        depends_on: vec![t2_id.to_string()],
                        ..Default::default()
                    },
                    TaskEntry {
                        id: t2_id.to_string(),
                        status: TaskStatus::Approved,
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    fs::write(
        root.join("forge/registry/manifest.json"),
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .unwrap();
    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["add", "."])
        .output()
        .unwrap();
    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["commit", "-m", "setup tasks in main"])
        .output()
        .unwrap();

    // Create branches for both
    for gid in &[&g1, &g2] {
        std::process::Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["checkout", "-b", &format!("task/{gid}")])
            .output()
            .unwrap();
        fs::write(root.join(format!("{gid}.txt")), "ok").unwrap();
        std::process::Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["add", "."])
            .output()
            .unwrap();
        std::process::Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["commit", "-m", "work"])
            .output()
            .unwrap();
        std::process::Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["checkout", "main"])
            .output()
            .unwrap();
    }

    let service = IndustrialMergeService::new(root.clone());
    service
        .perform_industrial_merge_all()
        .expect("Merge all should succeed");

    assert_eq!(
        registry::read_task(&tasks_dir.join(format!("{t1_id}.md")))
            .unwrap()
            .status,
        TaskStatus::Completed
    );
    assert_eq!(
        registry::read_task(&tasks_dir.join(format!("{t2_id}.md")))
            .unwrap()
            .status,
        TaskStatus::Completed
    );
}

#[test]
fn test_industrial_merge_semantic_conflict_resolution() {
    let sandbox_inst = Sandbox::new();
    let _guard = sandbox_inst.setup_all("TestProject").unwrap();
    let root = sandbox_inst.path();

    let global_id = "S0001-B001-T01";
    let manifest_path = root.join("forge/registry/manifest.json");

    // 1. Initial Manifest
    let mut manifest = Manifest {
        project: "Original".to_string(),
        version: "0.1.0".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                tasks: vec![TaskEntry {
                    id: "T01".to_string(),
                    status: TaskStatus::Approved,
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .unwrap();

    let task_path = root.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    let task = Task {
        id: "T01".to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    fs::create_dir_all(task_path.parent().unwrap()).unwrap();
    registry::write_task(&task_path, &task, None).unwrap();

    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["add", "."])
        .output()
        .unwrap();
    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["commit", "-m", "initial manifest and task"])
        .output()
        .unwrap();

    // 2. Change manifest in main
    manifest.version = "0.2.0".to_string();
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .unwrap();
    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["add", "forge/registry/manifest.json"])
        .output()
        .unwrap();
    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["commit", "-m", "bump version in main"])
        .output()
        .unwrap();

    // 3. Change manifest in task branch (different field to allow semantic merge)
    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["checkout", "-b", &format!("task/{global_id}"), "HEAD~1"])
        .output()
        .unwrap();
    let mut task_manifest = manifest.clone();
    task_manifest.version = "0.1.0".to_string(); // reset to base
    task_manifest.project = "Forge-Renamed".to_string();
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&task_manifest).unwrap(),
    )
    .unwrap();

    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["add", "."])
        .output()
        .unwrap();
    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["commit", "-m", "rename project in task"])
        .output()
        .unwrap();
    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["checkout", "main"])
        .output()
        .unwrap();

    // 4. Merge
    let service = IndustrialMergeService::new(root.clone());
    service
        .perform_industrial_merge(global_id)
        .expect("Merge with semantic conflict resolution should succeed");

    // 5. Verify
    let final_manifest_content = fs::read_to_string(&manifest_path).unwrap();
    let final_manifest: Manifest = serde_json::from_str(&final_manifest_content).unwrap();
    assert_eq!(final_manifest.version, "0.2.0");
    assert_eq!(final_manifest.project, "Forge-Renamed");
}

#[test]
fn test_industrial_merge_prunes_expired_archives_and_respects_zero_retention() {
    let sandbox_inst = Sandbox::new();
    let _guard = sandbox_inst.setup_all("TestProject").unwrap();
    let root = sandbox_inst.path();

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{spec_id}-{bp_id}-{task_id}");

    let tasks_dir = root.join(format!(
        "forge/registry/specifications/{spec_id}/blueprints/{bp_id}/tasks"
    ));
    fs::create_dir_all(&tasks_dir).unwrap();

    let task = Task {
        id: task_id.to_string(),
        title: "Prune Merge Task".to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    let task_path = tasks_dir.join(format!("{task_id}.md"));
    registry::write_task(&task_path, &task, None).unwrap();

    let manifest_path = root.join("forge/registry/manifest.json");
    let mut manifest = registry::read_manifest(&manifest_path, None).unwrap();
    manifest.specifications.push(SpecificationEntry {
        id: spec_id.to_string(),
        title: "Spec 1".to_string(),
        blueprints: vec![BlueprintEntry {
            id: bp_id.to_string(),
            title: "BP 1".to_string(),
            tasks: vec![TaskEntry {
                id: task_id.to_string(),
                title: "Prune Merge Task".to_string(),
                status: TaskStatus::Approved,
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    });
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .unwrap();

    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["add", "."])
        .output()
        .unwrap();
    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["commit", "-m", "init"])
        .output()
        .unwrap();

    let branch_name = format!("task/{global_id}");
    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["checkout", "-b", &branch_name])
        .output()
        .unwrap();
    fs::write(root.join("merged_file.txt"), "hello").unwrap();
    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["add", "."])
        .output()
        .unwrap();
    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["commit", "-m", "work"])
        .output()
        .unwrap();
    std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["checkout", "main"])
        .output()
        .unwrap();

    // Create a fresh runtime log for the merging task and an expired archived log
    let runtime_task_dir = root.join("forge/_runtime/tasks").join(&global_id);
    fs::create_dir_all(&runtime_task_dir).unwrap();
    fs::write(runtime_task_dir.join("fresh.log"), "fresh").unwrap();

    let expired_dir = root.join("forge/_runtime/archives/S0000-B001-T01");
    fs::create_dir_all(&expired_dir).unwrap();
    let expired_log = expired_dir.join("old.log");
    fs::write(&expired_log, "expired").unwrap();
    std::process::Command::new("touch")
        .arg("-t")
        .arg("200001010000")
        .arg(&expired_log)
        .status()
        .unwrap();

    // Also verify zero retention disables pruning when called directly
    forge_core::audit::AuditLog::prune_archives(&root, 0).unwrap();
    assert!(
        expired_log.exists(),
        "Zero retention should not delete expired archive"
    );

    // Perform merge with default 30-day retention: expired should be pruned, fresh kept
    let service = IndustrialMergeService::new(root.clone());
    service
        .perform_industrial_merge(&global_id)
        .expect("Merge should succeed");

    assert!(
        !expired_log.exists(),
        "Expired archive should be pruned during merge finalization"
    );
    assert!(
        !expired_dir.exists(),
        "Empty expired archive dir should be cleaned up"
    );
    assert!(
        root.join("forge/_runtime/archives")
            .join(&global_id)
            .join("fresh.log")
            .exists(),
        "Newly archived log should be preserved"
    );
}

use super::dashboard::*;
use super::detail::*;
use super::ui::*;
use forge_core::pure::task_machine::BlueprintStatus;
use forge_core::registry::{Manifest, SpecificationEntry, TaskStatus};
use std::fs;
use tempfile::tempdir;

#[test]
fn test_get_dashboard_data_basic() {
    let temp = tempdir().unwrap();
    let path = temp.path();

    let manifest = Manifest {
        project: "Test".to_string(),
        version: "1".to_string(),
        production_schedule: Some(vec!["S2".to_string()]),
        specifications: vec![
            SpecificationEntry {
                id: "S1".to_string(),
                title: "S1".to_string(),
                file: "S1.md".to_string(),
                blueprint: Some("B1".to_string()),
                status: Some(BlueprintStatus::Approved),
            },
            SpecificationEntry {
                id: "S2".to_string(),
                title: "S2".to_string(),
                file: "S2.md".to_string(),
                blueprint: Some("B2".to_string()),
                status: Some(BlueprintStatus::Approved),
            },
            SpecificationEntry {
                id: "S3".to_string(),
                title: "Strategic".to_string(),
                file: "S3.md".to_string(),
                blueprint: None,
                status: Some(BlueprintStatus::Approved),
            },
            SpecificationEntry {
                id: "S0000".to_string(),
                title: "Vision".to_string(),
                file: "S0.md".to_string(),
                blueprint: None,
                status: Some(BlueprintStatus::Approved),
            },
        ],
        ..Default::default()
    };

    // Create mock files so compute_status works
    fs::write(path.join("S1.md"), "# S1\nStatus: APPROVED").unwrap();
    fs::write(path.join("S2.md"), "# S2\nStatus: APPROVED").unwrap();
    fs::write(path.join("S3.md"), "# S3\nStatus: APPROVED").unwrap();

    let data = get_dashboard_data(path, &manifest).unwrap();

    // S2 is in schedule, so it's first
    assert_eq!(data.production_focus.unwrap().id, "S2");
    assert_eq!(data.backlog.len(), 1);
    assert_eq!(data.backlog[0].id, "S1");
    assert_eq!(data.strategic.len(), 1);
    assert_eq!(data.strategic[0].id, "S3");
    // S0000 should be ignored
    assert!(!data.strategic.iter().any(|s| s.id == "S0000"));
}

#[test]
fn test_get_dashboard_data_complex() {
    let temp = tempdir().unwrap();
    let path = temp.path();

    let manifest = Manifest {
        production_schedule: Some(vec!["S1".to_string()]),
        specifications: vec![
            SpecificationEntry {
                id: "S1".to_string(),
                file: "S1.md".to_string(),
                blueprint: Some("B1".to_string()),
                ..Default::default()
            },
            SpecificationEntry {
                id: "S2".to_string(),
                file: "S2.md".to_string(),
                blueprint: Some("B2".to_string()),
                ..Default::default()
            },
            SpecificationEntry {
                id: "S3".to_string(),
                file: "S3.md".to_string(),
                blueprint: Some("B3".to_string()),
                status: Some(BlueprintStatus::Verified),
                ..Default::default()
            },
            SpecificationEntry {
                id: "S4".to_string(),
                file: "S4.md".to_string(),
                blueprint: Some("B4".to_string()),
                status: Some(BlueprintStatus::Deprecated),
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    fs::write(path.join("S1.md"), "# S1\nStatus: IMPLEMENTATION").unwrap();
    fs::write(path.join("S2.md"), "# S2\nStatus: APPROVED").unwrap();
    fs::write(path.join("S3.md"), "# S3\nStatus: VERIFIED").unwrap();
    fs::write(path.join("S4.md"), "# S4\nStatus: DEPRECATED").unwrap();

    let data = get_dashboard_data(path, &manifest).unwrap();

    assert_eq!(data.production_focus.unwrap().id, "S1");
    assert_eq!(data.backlog.len(), 1);
    assert_eq!(data.backlog[0].id, "S2");
    assert_eq!(data.completed.len(), 2);
    assert!(data.completed.iter().any(|s| s.id == "S3"));
    assert!(data.completed.iter().any(|s| s.id == "S4"));
}

#[test]
fn test_get_dashboard_data_empty() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let manifest = Manifest::default();
    let data = get_dashboard_data(path, &manifest).unwrap();
    assert!(data.production_focus.is_none());
    assert!(data.backlog.is_empty());
    assert!(data.strategic.is_empty());
    assert!(data.completed.is_empty());
}

#[test]
fn test_get_dashboard_data_strategic_sorting() {
    let temp = tempdir().unwrap();
    let path = temp.path();

    let manifest = Manifest {
        specifications: vec![
            SpecificationEntry {
                id: "S2".to_string(),
                file: "S2.md".to_string(),
                blueprint: None,
                status: Some(BlueprintStatus::Approved),
                ..Default::default()
            },
            SpecificationEntry {
                id: "S1".to_string(),
                file: "S1.md".to_string(),
                blueprint: None,
                status: Some(BlueprintStatus::Approved),
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    fs::write(path.join("S1.md"), "# S1\nStatus: APPROVED").unwrap();
    fs::write(path.join("S2.md"), "# S2\nStatus: APPROVED").unwrap();

    let data = get_dashboard_data(path, &manifest).unwrap();
    // Strategic should be sorted by ID if not in schedule
    assert_eq!(data.strategic[0].id, "S1");
    assert_eq!(data.strategic[1].id, "S2");
}

#[test]
fn test_get_dashboard_data_status_fail() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let manifest = Manifest {
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            file: "nonexistent.md".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };
    // Should return Err because file is missing
    let data = get_dashboard_data(path, &manifest);
    assert!(data.is_err());
}

#[test]
fn test_display_spec_detail_mock() {
    let temp = tempdir().unwrap();
    let path = temp.path();

    let spec = SpecificationEntry {
        id: "S1".to_string(),
        title: "T1".to_string(),
        file: "S1.md".to_string(),
        blueprint: Some("B1".to_string()),
        ..Default::default()
    };

    fs::write(path.join("S1.md"), "# S1\nStatus: READY").unwrap();

    let b_dir = path.join("forge/registry/blueprints/B1");
    fs::create_dir_all(b_dir.join("tasks")).unwrap();

    let blueprint = forge_core::registry::Blueprint {
        id: "B1".to_string(),
        title: "B1 Title".to_string(),
        specification: "S1".to_string(),
        tasks: vec!["T1-1".to_string()],
        ..Default::default()
    };
    fs::write(
        b_dir.join("manifest.json"),
        serde_json::to_string(&blueprint).unwrap(),
    )
    .unwrap();

    let task = forge_core::registry::Task {
        id: "T1-1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(
        b_dir.join("tasks/T1-1.json"),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();

    let res = display_spec_detail(path, &spec);
    assert!(res.is_ok());
}

#[test]
fn test_display_spec_detail_missing_blueprint_manifest() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let spec = SpecificationEntry {
        id: "S1".to_string(),
        file: "S1.md".to_string(),
        blueprint: Some("B1".to_string()),
        ..Default::default()
    };
    fs::write(path.join("S1.md"), "# S1\nStatus: READY").unwrap();
    // Dir exists but no manifest.json
    fs::create_dir_all(path.join("forge/registry/blueprints/B1/tasks")).unwrap();

    let res = display_spec_detail(path, &spec);
    assert!(res.is_ok()); // Should gracefully skip blueprint details
}

#[test]
fn test_display_spec_detail_missing_task_file() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let spec = SpecificationEntry {
        id: "S1".to_string(),
        file: "S1.md".to_string(),
        blueprint: Some("B1".to_string()),
        ..Default::default()
    };
    fs::write(path.join("S1.md"), "# S1\nStatus: READY").unwrap();

    let b_dir = path.join("forge/registry/blueprints/B1");
    fs::create_dir_all(b_dir.join("tasks")).unwrap();

    let blueprint = forge_core::registry::Blueprint {
        id: "B1".to_string(),
        tasks: vec!["T1-1".to_string()],
        ..Default::default()
    };
    fs::write(
        b_dir.join("manifest.json"),
        serde_json::to_string(&blueprint).unwrap(),
    )
    .unwrap();
    // Dir exists, manifest exists, but T1-1.json is missing

    let res = display_spec_detail(path, &spec);
    assert!(res.is_ok());
}

#[test]
fn test_active_sorting_complex() {
    let temp = tempdir().unwrap();
    let path = temp.path();

    let manifest = Manifest {
        production_schedule: Some(vec!["S3".to_string(), "S1".to_string()]),
        specifications: vec![
            SpecificationEntry {
                id: "S1".to_string(),
                title: "S1".to_string(),
                file: "S1.md".to_string(),
                blueprint: Some("B1".to_string()),
                status: Some(BlueprintStatus::Approved),
            },
            SpecificationEntry {
                id: "S2".to_string(),
                title: "S2".to_string(),
                file: "S2.md".to_string(),
                blueprint: Some("B2".to_string()),
                status: Some(BlueprintStatus::Approved),
            },
            SpecificationEntry {
                id: "S3".to_string(),
                title: "S3".to_string(),
                file: "S3.md".to_string(),
                blueprint: Some("B3".to_string()),
                status: Some(BlueprintStatus::Approved),
            },
        ],
        ..Default::default()
    };

    fs::write(path.join("S1.md"), "# S1\nStatus: APPROVED").unwrap();
    fs::write(path.join("S2.md"), "# S2\nStatus: APPROVED").unwrap();
    fs::write(path.join("S3.md"), "# S3\nStatus: APPROVED").unwrap();

    let data = get_dashboard_data(path, &manifest).unwrap();
    // S3 is first in schedule
    assert_eq!(data.production_focus.unwrap().id, "S3");
    // Backlog should have S1 (next in schedule) and S2 (alphabetical since not in schedule)
    assert_eq!(data.backlog[0].id, "S1");
    assert_eq!(data.backlog[1].id, "S2");
}

#[test]
fn test_format_status_all_variants() {
    let variants = vec![
        "COMPLETED",
        "VERIFIED",
        "IN_PROGRESS",
        "IMPLEMENTATION",
        "REVIEW",
        "PROPOSED",
        "READY",
        "APPROVED",
        "DEPRECATED",
        "STUCK",
        "DEAD-LETTER",
        "MISSING",
    ];
    for v in variants {
        let formatted = format_status(v);
        assert!(formatted.contains(v));
    }
    assert_eq!(format_status("UNKNOWN"), "UNKNOWN");
}

#[test]
fn test_status_run_success() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let manifest = r#"{"project":"Test","version":"1","specifications":[]}"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    let res = super::run(path);
    assert!(res.is_ok());
}

#[test]
fn test_status_run_no_manifest() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    let res = super::run(path);
    assert!(res.is_err());
}

#[test]
fn test_status_run_comprehensive_ui() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    // Manifest with Focus, Backlog, Strategic, and Completed
    let manifest = r#"{
        "project": "Full Test",
        "version": "1",
        "production_schedule": ["S1"],
        "specifications": [
            { "id": "S1", "title": "Focus", "file": "S1.md", "blueprint": "B1" },
            { "id": "S2", "title": "Backlog", "file": "S2.md", "blueprint": "B2" },
            { "id": "S3", "title": "Strategic", "file": "S3.md", "blueprint": null },
            { "id": "S4", "title": "Done", "file": "S4.md", "blueprint": "B4", "status": "VERIFIED" }
        ]
    }"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    fs::write(path.join("S1.md"), "# S1\nStatus: APPROVED").unwrap();
    fs::write(path.join("S2.md"), "# S2\nStatus: APPROVED").unwrap();
    fs::write(path.join("S3.md"), "# S3\nStatus: APPROVED").unwrap();
    fs::write(path.join("S4.md"), "# S4\nStatus: VERIFIED").unwrap();

    // Mock blueprint/tasks for S1 to show detail
    let b1_dir = reg_dir.join("blueprints/B1/tasks");
    fs::create_dir_all(&b1_dir).unwrap();
    let blueprint = r#"{ "id": "B1", "title": "B1", "specification": "S1", "tasks": ["T1"] }"#;
    fs::write(reg_dir.join("blueprints/B1/manifest.json"), blueprint).unwrap();
    let task = r#"{ "id": "T1", "blueprint": "B1", "status": "READY", "ears_requirements": [] }"#;
    fs::write(b1_dir.join("T1.json"), task).unwrap();

    let res = super::run(path);
    assert!(res.is_ok());
}

use super::dashboard::*;
use super::detail::*;
use super::ui::*;
use forge_core::pure::task_machine::{BlueprintStatus, TaskStatus};
use forge_core::registry::{Manifest, SpecificationEntry, BlueprintEntry};
use forge_core::registry::manifest::TaskEntry;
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
                blueprints: vec![
                    BlueprintEntry {
                        id: "B1".to_string(),
                        title: "B1".to_string(),
                        status: Some(BlueprintStatus::Approved),
                        ..Default::default()
                    }
                ],
            },
            SpecificationEntry {
                id: "S2".to_string(),
                title: "S2".to_string(),
                blueprints: vec![
                    BlueprintEntry {
                        id: "B2".to_string(),
                        title: "B2".to_string(),
                        status: Some(BlueprintStatus::Approved),
                        ..Default::default()
                    }
                ],
            },
            SpecificationEntry {
                id: "S3".to_string(),
                title: "Strategic".to_string(),
                blueprints: vec![],
            },
            SpecificationEntry {
                id: "S0000".to_string(),
                title: "Vision".to_string(),
                blueprints: vec![],
            },
        ],
        ..Default::default()
    };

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
                title: "S1".to_string(),
                blueprints: vec![
                    BlueprintEntry {
                        id: "B1".to_string(),
                        status: Some(BlueprintStatus::Implementation),
                        ..Default::default()
                    }
                ],
            },
            SpecificationEntry {
                id: "S2".to_string(),
                title: "S2".to_string(),
                blueprints: vec![
                    BlueprintEntry {
                        id: "B2".to_string(),
                        status: Some(BlueprintStatus::Approved),
                        ..Default::default()
                    }
                ],
            },
            SpecificationEntry {
                id: "S3".to_string(),
                title: "S3".to_string(),
                blueprints: vec![
                    BlueprintEntry {
                        id: "B3".to_string(),
                        status: Some(BlueprintStatus::Verified),
                        ..Default::default()
                    }
                ],
            },
            SpecificationEntry {
                id: "S4".to_string(),
                title: "S4".to_string(),
                blueprints: vec![
                    BlueprintEntry {
                        id: "B4".to_string(),
                        status: Some(BlueprintStatus::Deprecated),
                        ..Default::default()
                    }
                ],
            },
        ],
        ..Default::default()
    };

    let data = get_dashboard_data(path, &manifest).unwrap();

    assert_eq!(data.production_focus.unwrap().id, "S1");
    assert_eq!(data.backlog.len(), 1);
    assert_eq!(data.backlog[0].id, "S2");
    assert_eq!(data.completed.len(), 2);
    assert!(data.completed.iter().any(|s| s.id == "S3"));
    assert!(data.completed.iter().any(|s| s.id == "S4"));
}

#[test]
fn test_display_spec_detail_mock() {
    let temp = tempdir().unwrap();
    let path = temp.path();

    let spec = SpecificationEntry {
        id: "S1".to_string(),
        title: "T1".to_string(),
        blueprints: vec![
            BlueprintEntry {
                id: "B1".to_string(),
                title: "B1 Title".to_string(),
                tasks: vec![
                    TaskEntry {
                        id: "T01".to_string(),
                        title: "Task 1".to_string(),
                        status: TaskStatus::Ready,
                    }
                ],
                ..Default::default()
            }
        ],
    };

    let res = display_spec_detail(path, &spec);
    assert!(res.is_ok());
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

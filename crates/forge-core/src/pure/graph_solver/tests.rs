use super::*;
use crate::pure::task_machine::{BlueprintStatus, ProjectPhase, SpecificationStatus, TaskStatus};
use crate::registry::Task;
use std::collections::HashMap;

#[test]
fn test_compute_project_phase() {
    let statuses = vec![
        SpecificationStatus::Draft,
        SpecificationStatus::Proposed,
        SpecificationStatus::Approved,
    ];
    assert_eq!(
        StatusEngine::compute_project_phase(&statuses),
        ProjectPhase::Planning
    );

    let statuses2 = vec![
        SpecificationStatus::Implementation,
        SpecificationStatus::Verified,
    ];
    assert_eq!(
        StatusEngine::compute_project_phase(&statuses2),
        ProjectPhase::Implementation
    );

    let mixed = vec![SpecificationStatus::Verified, SpecificationStatus::Draft];
    assert_eq!(
        StatusEngine::compute_project_phase(&mixed),
        ProjectPhase::Planning
    );

    let all_deprecated = vec![SpecificationStatus::Deprecated];
    assert_eq!(
        StatusEngine::compute_project_phase(&all_deprecated),
        ProjectPhase::Stabilization
    );
}

#[test]
fn test_compute_blueprint_status() {
    let tasks = vec![TaskStatus::Completed, TaskStatus::Completed];
    assert_eq!(
        StatusEngine::compute_blueprint_status(&tasks, None),
        BlueprintStatus::Verified
    );

    let tasks2 = vec![TaskStatus::Pending, TaskStatus::Pending];
    assert_eq!(
        StatusEngine::compute_blueprint_status(&tasks2, None),
        BlueprintStatus::Draft
    );

    let mixed = vec![TaskStatus::Completed, TaskStatus::Pending];
    assert_eq!(
        StatusEngine::compute_blueprint_status(&mixed, None),
        BlueprintStatus::Implementation
    );

    let all_deprecated = vec![TaskStatus::Deprecated];
    assert_eq!(
        StatusEngine::compute_blueprint_status(&all_deprecated, None),
        BlueprintStatus::Verified
    );

    // Test manual status overrides for Draft/Proposed
    assert_eq!(
        StatusEngine::compute_blueprint_status(&tasks, Some(BlueprintStatus::Draft)),
        BlueprintStatus::Draft
    );
    assert_eq!(
        StatusEngine::compute_blueprint_status(&tasks, Some(BlueprintStatus::Proposed)),
        BlueprintStatus::Proposed
    );

    // Test empty task list returns manual status
    assert_eq!(
        StatusEngine::compute_blueprint_status(&[], Some(BlueprintStatus::Implementation)),
        BlueprintStatus::Implementation
    );
}

#[test]
fn test_identify_promotable_tasks() {
    let mut all_tasks = HashMap::new();
    all_tasks.insert(
        "T1".to_string(),
        Task {
            id: "T1".to_string(),
            status: TaskStatus::Completed,
            ..Default::default()
        },
    );
    all_tasks.insert(
        "T2".to_string(),
        Task {
            id: "T2".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["T1".to_string()],
            ..Default::default()
        },
    );

    let promotable = DependencyResolver::identify_promotable_tasks(&all_tasks);
    assert_eq!(promotable, vec!["T2".to_string()]);
}

#[test]
fn test_sort_tasks_for_execution() {
    let mut all_tasks = HashMap::new();
    all_tasks.insert(
        "T1".to_string(),
        Task {
            id: "T1".to_string(),
            ..Default::default()
        },
    );
    all_tasks.insert(
        "T2".to_string(),
        Task {
            id: "T2".to_string(),
            depends_on: vec!["T1".to_string()],
            ..Default::default()
        },
    );

    let target = vec!["T2".to_string(), "T1".to_string()];
    let sorted = DependencyResolver::sort_tasks_for_execution(&target, &all_tasks);
    assert_eq!(sorted, vec!["T1".to_string(), "T2".to_string()]);
}

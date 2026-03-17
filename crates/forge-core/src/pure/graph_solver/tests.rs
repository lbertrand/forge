use super::*;
use crate::pure::task_machine::{BlueprintStatus, ProjectPhase, TaskStatus};
use crate::registry::Task;
use std::collections::HashMap;

#[test]
fn test_compute_project_phase() {
    let statuses = vec![
        BlueprintStatus::Draft,
        BlueprintStatus::Proposed,
        BlueprintStatus::Approved,
    ];
    assert_eq!(
        StatusEngine::compute_project_phase(&statuses),
        ProjectPhase::Planning
    );

    let statuses2 = vec![BlueprintStatus::Implementation, BlueprintStatus::Verified];
    assert_eq!(
        StatusEngine::compute_project_phase(&statuses2),
        ProjectPhase::Review
    );

    let mixed = vec![BlueprintStatus::Verified, BlueprintStatus::Draft];
    assert_eq!(
        StatusEngine::compute_project_phase(&mixed),
        ProjectPhase::Implementation
    );

    let all_deprecated = vec![BlueprintStatus::Deprecated];
    assert_eq!(
        StatusEngine::compute_project_phase(&all_deprecated),
        ProjectPhase::Idle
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
        BlueprintStatus::Approved
    );

    let mixed = vec![TaskStatus::Completed, TaskStatus::Pending];
    assert_eq!(
        StatusEngine::compute_blueprint_status(&mixed, None),
        BlueprintStatus::Implementation
    );

    let all_deprecated = vec![TaskStatus::Deprecated];
    assert_eq!(
        StatusEngine::compute_blueprint_status(&all_deprecated, None),
        BlueprintStatus::Deprecated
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

    // Test manual status rank precedence
    assert_eq!(
        StatusEngine::compute_blueprint_status(&tasks, Some(BlueprintStatus::Deprecated)),
        BlueprintStatus::Deprecated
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
    all_tasks.insert(
        "T3".to_string(),
        Task {
            id: "T3".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["T4".to_string()], // Missing dependency
            ..Default::default()
        },
    );
    all_tasks.insert(
        "T5".to_string(),
        Task {
            id: "T5".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["T6".to_string()],
            ..Default::default()
        },
    );
    all_tasks.insert(
        "T6".to_string(),
        Task {
            id: "T6".to_string(),
            status: TaskStatus::Ready, // Not Completed/Deprecated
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

#[test]
fn test_sort_tasks_with_production_schedule() {
    let mut all_tasks = HashMap::new();
    // T1 from S1
    all_tasks.insert(
        "B0001-T01".to_string(),
        Task {
            id: "B0001-T01".to_string(),
            ..Default::default()
        },
    );
    // T2 from S2
    all_tasks.insert(
        "B0002-T01".to_string(),
        Task {
            id: "B0002-T01".to_string(),
            ..Default::default()
        },
    );
    // T3 from S3 (not in schedule)
    all_tasks.insert(
        "B0003-T01".to_string(),
        Task {
            id: "B0003-T01".to_string(),
            ..Default::default()
        },
    );

    let target = vec![
        "B0001-T01".to_string(),
        "B0002-T01".to_string(),
        "B0003-T01".to_string(),
    ];

    // Case 1: Prioritize S2 over S1
    let schedule = Some(vec!["S0002".to_string(), "S0001".to_string()]);
    let sorted =
        DependencyResolver::sort_tasks_for_execution_with_schedule(&target, &all_tasks, &schedule);
    // S2 comes first, then S1, then others
    assert_eq!(
        sorted,
        vec![
            "B0002-T01".to_string(),
            "B0001-T01".to_string(),
            "B0003-T01".to_string()
        ]
    );

    // Case 2: Dependencies still take precedence
    all_tasks.get_mut("B0002-T01").unwrap().depends_on = vec!["B0001-T01".to_string()];
    let sorted_deps =
        DependencyResolver::sort_tasks_for_execution_with_schedule(&target, &all_tasks, &schedule);
    // Even though S2 is higher priority, T2 depends on T1, so T1 must come first.
    assert_eq!(
        sorted_deps,
        vec![
            "B0001-T01".to_string(),
            "B0002-T01".to_string(),
            "B0003-T01".to_string()
        ]
    );
}

#[test]
fn test_cycle_detection() {
    let mut all_tasks = HashMap::new();
    all_tasks.insert(
        "T1".to_string(),
        Task {
            id: "T1".to_string(),
            depends_on: vec!["T2".to_string()],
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

    let target = vec!["T1".to_string()];
    let sorted = DependencyResolver::sort_tasks_for_execution(&target, &all_tasks);
    assert!(sorted.is_empty());
}

#[test]
fn test_sort_tasks_empty() {
    let sorted = DependencyResolver::sort_tasks_for_execution(&[], &HashMap::new());
    assert!(sorted.is_empty());
}

#[test]
fn test_patch_markdown_status() {
    let content = "# Header\n\nSome content.";
    let patched = StatusEngine::patch_markdown_status(content, "VERIFIED");
    assert!(patched.contains("Status: VERIFIED"));
}

#[test]
fn test_patch_blueprint_markdown() {
    let content = "# Blueprint\n\n## 5. TASK LIST\n| ID | Title | Status |\n|----|-------|--------|\n| Existing | Table | Content |\n";
    let task = Task {
        id: "B1-T1".to_string(),
        title: "T1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    let patched =
        StatusEngine::patch_blueprint_markdown("B1", content, "READY", std::slice::from_ref(&task));
    assert!(patched.contains("Status: READY"));
    assert!(patched.contains("| B1-T1 | T1 | READY |"));
    assert!(!patched.contains("| Existing | Table |"));

    let no_list = "# Blueprint\n\nSome text.";
    let task2 = Task {
        id: "B1-T2".to_string(),
        title: "T2".to_string(),
        status: TaskStatus::Completed,
        ..Default::default()
    };
    let patched_no_list = StatusEngine::patch_blueprint_markdown(
        "B1",
        no_list,
        "VERIFIED",
        std::slice::from_ref(&task2),
    );
    assert!(patched_no_list.contains("Status: VERIFIED"));
    assert!(patched_no_list.contains("| B1-T2 | T2 | COMPLETED |"));
    let with_footer =
        "# Blueprint\n\n## 5. TASK LIST\n| ID | Status |\n\n## 6. FOOTER\nFooter content.";
    let patched_footer =
        StatusEngine::patch_blueprint_markdown("B1", with_footer, "READY", &[task]);
    assert!(patched_footer.contains("## 6. FOOTER"));
    assert!(patched_footer.contains("Footer content."));
}

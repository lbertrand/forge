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

    // Test all deprecated tasks returns Deprecated blueprint status
    let deprecated_tasks = vec![TaskStatus::Deprecated, TaskStatus::Deprecated];
    assert_eq!(
        StatusEngine::compute_blueprint_status(&deprecated_tasks, None),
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
    all_tasks.insert(
        "T7".to_string(),
        Task {
            id: "T7".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["T8".to_string()],
            ..Default::default()
        },
    );
    all_tasks.insert(
        "T8".to_string(),
        Task {
            id: "T8".to_string(),
            status: TaskStatus::Deprecated, // Satisfied
            ..Default::default()
        },
    );

    let promotable = DependencyResolver::identify_promotable_tasks(&all_tasks);
    let mut expected = vec!["T2".to_string(), "T7".to_string()];
    expected.sort();
    assert_eq!(promotable, expected);
}

#[test]
fn test_patch_markdown_status_edge_cases() {
    // Empty content
    let empty = "";
    let patched_empty = StatusEngine::patch_markdown_status(empty, "READY");
    assert_eq!(patched_empty, "Status: READY\n");

    // Content with no header and no status
    let no_header = "Just some text.";
    let patched_no_header = StatusEngine::patch_markdown_status(no_header, "READY");
    assert_eq!(patched_no_header, "Status: READY\n\nJust some text.\n");

    // Content with empty second line
    let empty_second = "# Header\n\nSome content.";
    let patched_empty_second = StatusEngine::patch_markdown_status(empty_second, "READY");
    assert!(patched_empty_second.contains("Status: READY"));
    assert!(patched_empty_second.contains("# Header"));

    // Content with status at the end
    let status_at_end = "# Header\nContent\nStatus: DRAFT";
    let patched_at_end = StatusEngine::patch_markdown_status(status_at_end, "READY");
    assert!(patched_at_end.contains("Status: READY"));
    assert!(!patched_at_end.contains("Status: DRAFT"));

    // Potential data loss case: empty line at index 1 followed by status later
    let lossy = "# Header\n\nStatus: DRAFT\nBody";
    let patched_lossy = StatusEngine::patch_markdown_status(lossy, "READY");
    // If the bug exists, the empty line between Header and Status will be gone
    assert!(
        patched_lossy.contains("# Header\n\nStatus: READY\nBody"),
        "Expected empty line to be preserved"
    );

    // Truly empty string
    let empty = "";
    let patched = StatusEngine::patch_markdown_status(empty, "READY");
    assert_eq!(patched, "Status: READY\n");

    // Content without header or status
    let raw = "No header here.";
    let patched_raw = StatusEngine::patch_markdown_status(raw, "READY");
    assert_eq!(patched_raw, "Status: READY\n\nNo header here.\n");
}

#[test]
fn test_extract_spec_id() {
    assert_eq!(DependencyResolver::extract_spec_id("B0001-T01"), "S0001");
    assert_eq!(DependencyResolver::extract_spec_id("B1234-T567"), "S1234");
    assert_eq!(DependencyResolver::extract_spec_id("X0001-T01"), "X0001");
    assert_eq!(DependencyResolver::extract_spec_id("OTHER-TASK"), "OTHER");
    assert_eq!(
        DependencyResolver::extract_spec_id("NO_HYPHEN"),
        "NO_HYPHEN"
    );
}

#[test]
fn test_render_task_table_empty() {
    let table = StatusEngine::render_task_table(&[]);
    assert_eq!(table, "| ID | Title | Status |\n|----|-------|--------|\n");
}

#[test]
fn test_patch_blueprint_task_list_no_header() {
    let content = "# Blueprint\n\nSome content.";
    let tasks = vec![Task {
        id: "T1".to_string(),
        title: "Title".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    }];
    let patched = StatusEngine::patch_blueprint_task_list(content, &tasks);
    assert!(patched.contains("## 5. TASK LIST"));
    assert!(patched.contains("| T1 | Title | READY |"));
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

    // No header, no empty line before content
    let raw_content = "Just some content.\nMore content.";
    let patched_raw = StatusEngine::patch_blueprint_markdown("B1", raw_content, "READY", &[]);
    assert!(patched_raw.contains("# B1\n\nStatus: READY\n\nJust some content."));
}

#[test]
fn test_sort_tasks_with_schedule_tie_break() {
    let mut all_tasks = HashMap::new();
    // Two tasks from S3 (not in schedule)
    all_tasks.insert(
        "B0003-T02".to_string(),
        Task {
            id: "B0003-T02".to_string(),
            ..Default::default()
        },
    );
    all_tasks.insert(
        "B0003-T01".to_string(),
        Task {
            id: "B0003-T01".to_string(),
            ..Default::default()
        },
    );

    let target = vec!["B0003-T02".to_string(), "B0003-T01".to_string()];
    let schedule = Some(vec!["S0001".to_string()]);
    let sorted =
        DependencyResolver::sort_tasks_for_execution_with_schedule(&target, &all_tasks, &schedule);

    // Both are not in schedule, so they should be sorted by ID: T01 before T02
    assert_eq!(
        sorted,
        vec!["B0003-T01".to_string(), "B0003-T02".to_string()]
    );
}

#[test]
fn test_patch_blueprint_task_list_with_footer() {
    let content =
        "# Blueprint\n\n## 5. TASK LIST\n| Old | Table |\n\n## 6. FOOTER\nFooter content.";
    let tasks = vec![Task {
        id: "T1".to_string(),
        title: "Title".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    }];
    let patched = StatusEngine::patch_blueprint_task_list(content, &tasks);
    assert!(patched.contains("## 5. TASK LIST"));
    assert!(patched.contains("| T1 | Title | READY |"));
    assert!(patched.contains("## 6. FOOTER"));
    assert!(patched.contains("Footer content."));

    // Additional case for coverage: header immediately after task list
    let content2 = "## TASK LIST\n| Old |\n## NEXT";
    let patched2 = StatusEngine::patch_blueprint_task_list(content2, &tasks);
    assert!(patched2.contains("## NEXT"));
}

#[test]
fn test_sort_tasks_with_schedule_tie_break_exhaustive() {
    let mut all_tasks = HashMap::new();
    // Several tasks from same non-scheduled blueprint
    for i in 1..=5 {
        let id = format!("B0003-T{:02}", i);
        all_tasks.insert(
            id.clone(),
            Task {
                id,
                ..Default::default()
            },
        );
    }

    let target = vec![
        "B0003-T05".to_string(),
        "B0003-T01".to_string(),
        "B0003-T03".to_string(),
        "B0003-T02".to_string(),
        "B0003-T04".to_string(),
    ];
    let schedule = Some(vec!["S0001".to_string()]);
    let sorted =
        DependencyResolver::sort_tasks_for_execution_with_schedule(&target, &all_tasks, &schedule);

    let expected = vec![
        "B0003-T01".to_string(),
        "B0003-T02".to_string(),
        "B0003-T03".to_string(),
        "B0003-T04".to_string(),
        "B0003-T05".to_string(),
    ];
    assert_eq!(sorted, expected);
}

#[test]
fn test_sort_tasks_with_missing_dependency() {
    let mut all_tasks = HashMap::new();
    all_tasks.insert(
        "T1".to_string(),
        Task {
            id: "T1".to_string(),
            depends_on: vec!["MISSING".to_string()],
            ..Default::default()
        },
    );

    let target = vec!["T1".to_string()];
    let sorted = DependencyResolver::sort_tasks_for_execution(&target, &all_tasks);

    // T1 should still be in sorted even if its dependency is missing from the map
    // (the resolver gracefully handles missing tasks in the map by doing nothing for them)
    assert_eq!(sorted, vec!["T1".to_string()]);
}

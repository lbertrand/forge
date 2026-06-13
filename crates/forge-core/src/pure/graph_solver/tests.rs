use super::*;
use crate::pure::graph_solver::ResolverTask;
use crate::pure::task_machine::{BlueprintStatus, ProjectPhase, SpecificationStatus, TaskStatus};
use std::collections::HashMap;

mod when_computing_project_phase {
    use super::*;

    #[test]
    fn should_correctly_identify_phases() {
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

        assert_eq!(StatusEngine::compute_project_phase(&[]), ProjectPhase::Idle);
    }

    #[test]
    fn should_identify_stabilization_phase_for_mixed_statuses() {
        let mixed = vec![
            SpecificationStatus::Verified,
            SpecificationStatus::Deprecated,
        ];
        assert_eq!(
            StatusEngine::compute_project_phase(&mixed),
            ProjectPhase::Stabilization
        );
    }
}

mod when_computing_blueprint_status {
    use super::*;

    #[test]
    fn should_correctly_compute_status_from_task_list() {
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

        let all_deprecated_long = vec![TaskStatus::Deprecated, TaskStatus::Deprecated];
        assert_eq!(
            StatusEngine::compute_blueprint_status(&all_deprecated_long, None),
            BlueprintStatus::Deprecated
        );

        let mixed_deprecated = vec![TaskStatus::Completed, TaskStatus::Deprecated];
        assert_eq!(
            StatusEngine::compute_blueprint_status(&mixed_deprecated, None),
            BlueprintStatus::Verified
        );

        // Exhaustive test for Implementation-triggering statuses
        let impl_trigger_statuses = vec![
            TaskStatus::Ready,
            TaskStatus::InProgress,
            TaskStatus::Review,
            TaskStatus::Proposed,
            TaskStatus::Approved,
            TaskStatus::Stuck,
            TaskStatus::DeadLetter,
        ];

        for status in impl_trigger_statuses {
            assert_eq!(
                StatusEngine::compute_blueprint_status(&[status], None),
                BlueprintStatus::Implementation,
                "Status {:?} should trigger Implementation",
                status
            );
        }
    }

    #[test]
    fn should_respect_manual_overrides() {
        let tasks = vec![TaskStatus::Completed, TaskStatus::Completed];
        assert_eq!(
            StatusEngine::compute_blueprint_status(&tasks, Some(BlueprintStatus::Draft)),
            BlueprintStatus::Draft
        );
        assert_eq!(
            StatusEngine::compute_blueprint_status(&tasks, Some(BlueprintStatus::Proposed)),
            BlueprintStatus::Proposed
        );
    }

    #[test]
    fn should_return_manual_override_for_empty_tasks() {
        assert_eq!(
            StatusEngine::compute_blueprint_status(&[], Some(BlueprintStatus::Implementation)),
            BlueprintStatus::Implementation
        );
    }

    #[test]
    fn should_default_to_approved_for_pending_tasks_if_no_current_status() {
        assert_eq!(
            StatusEngine::compute_blueprint_status(&[TaskStatus::Pending], None),
            BlueprintStatus::Approved
        );
    }
}

mod when_resolving_task_status {
    use super::*;

    #[test]
    fn should_prefer_resolved_status_over_pending() {
        assert_eq!(
            StatusEngine::resolve_task_status(Some(TaskStatus::Ready), TaskStatus::Pending),
            TaskStatus::Ready
        );
        assert_eq!(
            StatusEngine::resolve_task_status(None, TaskStatus::Pending),
            TaskStatus::Pending
        );
    }
}

mod when_computing_specification_status {
    use super::*;

    #[test]
    fn should_correctly_compute_status_from_blueprints() {
        let blueprints = vec![BlueprintStatus::Verified, BlueprintStatus::Verified];
        assert_eq!(
            StatusEngine::compute_specification_status(&blueprints, None),
            SpecificationStatus::Verified
        );

        let blueprints2 = vec![BlueprintStatus::Implementation, BlueprintStatus::Verified];
        assert_eq!(
            StatusEngine::compute_specification_status(&blueprints2, None),
            SpecificationStatus::Implementation
        );

        let blueprints3 = vec![BlueprintStatus::Proposed, BlueprintStatus::Verified];
        assert_eq!(
            StatusEngine::compute_specification_status(&blueprints3, None),
            SpecificationStatus::Proposed
        );

        let blueprints4 = vec![BlueprintStatus::Draft, BlueprintStatus::Verified];
        assert_eq!(
            StatusEngine::compute_specification_status(&blueprints4, None),
            SpecificationStatus::Draft
        );

        let blueprints5 = vec![BlueprintStatus::Approved, BlueprintStatus::Verified];
        assert_eq!(
            StatusEngine::compute_specification_status(&blueprints5, None),
            SpecificationStatus::Approved
        );

        let all_deprecated = vec![BlueprintStatus::Deprecated];
        assert_eq!(
            StatusEngine::compute_specification_status(&all_deprecated, None),
            SpecificationStatus::Deprecated
        );
    }

    #[test]
    fn should_respect_manual_override_if_blueprints_are_empty() {
        assert_eq!(
            StatusEngine::compute_specification_status(&[], Some(SpecificationStatus::Draft)),
            SpecificationStatus::Draft
        );
    }
}

mod when_extracting_spec_id {
    use super::*;

    #[test]
    fn should_extract_id_consistently() {
        assert_eq!(
            DependencyResolver::extract_spec_id("S0001-B001-T01"),
            "S0001"
        );
        assert_eq!(DependencyResolver::extract_spec_id("NO-DASH"), "NO");
        assert_eq!(DependencyResolver::extract_spec_id(""), "");
    }
}

mod when_identifying_promotable_tasks {
    use super::*;

    #[test]
    fn should_identify_pending_tasks_with_satisfied_dependencies() {
        let mut all_tasks = HashMap::new();
        all_tasks.insert(
            "T1".to_string(),
            ResolverTask {
                id: "T1".to_string(),
                status: TaskStatus::Completed,
                depends_on: vec![],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );
        all_tasks.insert(
            "T2".to_string(),
            ResolverTask {
                id: "T2".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["T1".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        let promotable = DependencyResolver::identify_promotable_tasks(&all_tasks);
        assert_eq!(promotable, vec!["T2".to_string()]);
    }

    #[test]
    fn should_identify_promotable_tasks_with_deprecated_dependencies() {
        let mut all_tasks = HashMap::new();
        all_tasks.insert(
            "T1".to_string(),
            ResolverTask {
                id: "T1".to_string(),
                status: TaskStatus::Deprecated,
                depends_on: vec![],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );
        all_tasks.insert(
            "T2".to_string(),
            ResolverTask {
                id: "T2".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["T1".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        let promotable = DependencyResolver::identify_promotable_tasks(&all_tasks);
        assert_eq!(promotable, vec!["T2".to_string()]);
    }

    #[test]
    fn should_not_promote_tasks_with_missing_dependencies() {
        let mut all_tasks = HashMap::new();
        all_tasks.insert(
            "T2".to_string(),
            ResolverTask {
                id: "T2".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["MISSING".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        let promotable = DependencyResolver::identify_promotable_tasks(&all_tasks);
        assert!(promotable.is_empty());
    }

    #[test]
    fn should_not_promote_tasks_with_unsatisfied_dependencies() {
        let mut all_tasks = HashMap::new();
        all_tasks.insert(
            "T1".to_string(),
            ResolverTask {
                id: "T1".to_string(),
                status: TaskStatus::InProgress,
                depends_on: vec![],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );
        all_tasks.insert(
            "T2".to_string(),
            ResolverTask {
                id: "T2".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["T1".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        let promotable = DependencyResolver::identify_promotable_tasks(&all_tasks);
        assert!(promotable.is_empty());
    }

    #[test]
    fn should_resolve_relative_dependency_ids() {
        let mut all_tasks = HashMap::new();
        let spec = "S1";
        let bp = "B1";
        let t1_id = format!("{}-{}-T1", spec, bp);
        let t2_id = format!("{}-{}-T2", spec, bp);

        all_tasks.insert(
            t1_id.clone(),
            ResolverTask {
                id: "T1".to_string(),
                blueprint: bp.to_string(),
                specification: spec.to_string(),
                status: TaskStatus::Completed,
                depends_on: vec![],
                blocks: vec![],
            },
        );

        let t2 = ResolverTask {
            id: "T2".to_string(),
            blueprint: bp.to_string(),
            specification: spec.to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["T1".to_string()], // Relative ID
            blocks: vec![],
        };
        all_tasks.insert(t2_id.clone(), t2);

        let promotable = DependencyResolver::identify_promotable_tasks(&all_tasks);
        assert!(promotable.contains(&t2_id));
    }
}

mod when_sorting_tasks_for_execution {
    use super::*;

    #[test]
    fn should_topologically_sort_tasks_by_dependency() {
        let mut all_tasks = HashMap::new();
        all_tasks.insert(
            "T1".to_string(),
            ResolverTask {
                id: "T1".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec![],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );
        all_tasks.insert(
            "T2".to_string(),
            ResolverTask {
                id: "T2".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["T1".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        let target = vec!["T2".to_string(), "T1".to_string()];
        let sorted = DependencyResolver::sort_tasks_for_execution(&target, &all_tasks);
        assert_eq!(sorted, vec!["T1".to_string(), "T2".to_string()]);
    }

    #[test]
    fn should_respect_explicit_schedule_priority() {
        let mut all_tasks = HashMap::new();
        all_tasks.insert(
            "S1-B1-T1".to_string(),
            ResolverTask {
                id: "T1".to_string(),
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec![],
                blocks: vec![],
            },
        );
        all_tasks.insert(
            "S2-B1-T1".to_string(),
            ResolverTask {
                id: "T1".to_string(),
                specification: "S2".to_string(),
                blueprint: "B1".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec![],
                blocks: vec![],
            },
        );

        let target = vec!["S2-B1-T1".to_string(), "S1-B1-T1".to_string()];
        let schedule = Some(vec!["S1".to_string(), "S2".to_string()]);

        let sorted = DependencyResolver::sort_tasks_for_execution_with_schedule(
            &target,
            &all_tasks,
            &schedule,
        );
        assert_eq!(sorted, vec!["S1-B1-T1".to_string(), "S2-B1-T1".to_string()]);

        // Reverse schedule
        let schedule2 = Some(vec!["S2".to_string(), "S1".to_string()]);
        let sorted2 = DependencyResolver::sort_tasks_for_execution_with_schedule(
            &target,
            &all_tasks,
            &schedule2,
        );
        assert_eq!(
            sorted2,
            vec!["S2-B1-T1".to_string(), "S1-B1-T1".to_string()]
        );
    }

    #[test]
    fn should_return_empty_if_cycles_exist() {
        let mut all_tasks = HashMap::new();
        all_tasks.insert(
            "T1".to_string(),
            ResolverTask {
                id: "T1".to_string(),
                depends_on: vec!["T2".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
                status: TaskStatus::Pending,
            },
        );
        all_tasks.insert(
            "T2".to_string(),
            ResolverTask {
                id: "T2".to_string(),
                depends_on: vec!["T1".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
                status: TaskStatus::Pending,
            },
        );

        let target = vec!["T1".to_string()];
        let sorted = DependencyResolver::sort_tasks_for_execution(&target, &all_tasks);
        assert!(sorted.is_empty());
    }

    #[test]
    fn should_include_missing_dependency_in_sorted_list() {
        let mut all_tasks = HashMap::new();
        all_tasks.insert(
            "T1".to_string(),
            ResolverTask {
                id: "T1".to_string(),
                depends_on: vec!["T_MISSING".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
                status: TaskStatus::Pending,
            },
        );
        let target = vec!["T1".to_string(), "T_MISSING".to_string()];
        let sorted = DependencyResolver::sort_tasks_for_execution(&target, &all_tasks);
        assert_eq!(sorted, vec!["T_MISSING".to_string(), "T1".to_string()]);
    }

    #[test]
    fn should_sort_alphabetically_if_not_in_schedule() {
        let all_tasks = HashMap::new();
        let schedule = Some(vec!["S0001".to_string()]);
        let target = vec!["S0002-B001-T02".to_string(), "S0002-B001-T01".to_string()];
        let sorted = DependencyResolver::sort_tasks_for_execution_with_schedule(
            &target,
            &all_tasks,
            &schedule,
        );
        assert_eq!(
            sorted,
            vec!["S0002-B001-T01".to_string(), "S0002-B001-T02".to_string()]
        );
    }

    #[test]
    fn should_respect_exact_id_priorities_in_schedule() {
        let all_tasks = HashMap::new();
        let target = vec!["S1-B1-T2".to_string(), "S1-B1-T1".to_string()];
        let schedule = Some(vec!["S1-B1-T1".to_string(), "S1-B1-T2".to_string()]);

        let sorted = DependencyResolver::sort_tasks_for_execution_with_schedule(
            &target,
            &all_tasks,
            &schedule,
        );
        assert_eq!(sorted, vec!["S1-B1-T1".to_string(), "S1-B1-T2".to_string()]);
    }

    #[test]
    fn should_respect_mixed_priorities_in_schedule() {
        let all_tasks = HashMap::new();
        let target = vec![
            "S1-B1-T3".to_string(),
            "S1-B1-T2".to_string(),
            "S1-B1-T1".to_string(),
        ];
        let schedule = Some(vec!["S1-B1-T2".to_string(), "S1".to_string()]);

        let sorted = DependencyResolver::sort_tasks_for_execution_with_schedule(
            &target,
            &all_tasks,
            &schedule,
        );
        assert_eq!(
            sorted,
            vec![
                "S1-B1-T2".to_string(),
                "S1-B1-T1".to_string(),
                "S1-B1-T3".to_string()
            ]
        );
    }

    #[test]
    fn should_gracefully_handle_missing_tasks_in_map() {
        let all_tasks = HashMap::new();
        let target = vec!["MISSING".to_string()];
        let sorted = DependencyResolver::sort_tasks_for_execution(&target, &all_tasks);
        assert_eq!(sorted, vec!["MISSING".to_string()]);
    }

    #[test]
    fn should_skip_already_visited_tasks_without_duplicates() {
        let mut all_tasks = HashMap::new();
        all_tasks.insert(
            "T1".to_string(),
            ResolverTask {
                id: "T1".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec![],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );
        let target = vec!["T1".to_string(), "T1".to_string()];
        let sorted = DependencyResolver::sort_tasks_for_execution(&target, &all_tasks);
        assert_eq!(sorted, vec!["T1".to_string()]);
    }
}

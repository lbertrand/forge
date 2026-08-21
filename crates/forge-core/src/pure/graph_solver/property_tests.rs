use crate::pure::graph_solver::*;
use crate::pure::task_machine::{BlueprintStatus, ProjectPhase, SpecificationStatus, TaskStatus};
use proptest::prelude::*;

// Custom strategies for status types
fn any_specification_status() -> impl Strategy<Value = SpecificationStatus> {
    prop_oneof![
        Just(SpecificationStatus::Draft),
        Just(SpecificationStatus::Proposed),
        Just(SpecificationStatus::Approved),
        Just(SpecificationStatus::Implementation),
        Just(SpecificationStatus::Verified),
        Just(SpecificationStatus::Deprecated),
    ]
}

fn any_task_status() -> impl Strategy<Value = TaskStatus> {
    prop_oneof![
        Just(TaskStatus::Pending),
        Just(TaskStatus::Ready),
        Just(TaskStatus::InProgress),
        Just(TaskStatus::Review),
        Just(TaskStatus::Proposed),
        Just(TaskStatus::Approved),
        Just(TaskStatus::Completed),
        Just(TaskStatus::Stuck),
        Just(TaskStatus::Deprecated),
        Just(TaskStatus::DeadLetter),
    ]
}

impl Arbitrary for ResolverTask {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
        (
            "[a-zA-Z0-9_-]*",                              // id
            any_task_status(),                             // status
            prop::collection::vec("[a-zA-Z0-9_-]*", 0..3), // depends_on
            prop::collection::vec("[a-zA-Z0-9_-]*", 0..3), // blocks
            "[a-zA-Z0-9_-]*",                              // specification
            "[a-zA-Z0-9_-]*",                              // blueprint
        )
            .prop_map(
                |(id, status, depends_on, blocks, specification, blueprint)| ResolverTask {
                    id,
                    status,
                    depends_on,
                    blocks,
                    specification,
                    blueprint,
                },
            )
            .boxed()
    }
}

proptest! {
    #[test]
    fn test_project_phase_invariants(statuses in prop::collection::vec(any_specification_status(), 1..20)) {
        let phase = StatusEngine::compute_project_phase(&statuses);

        // INVARIANT: If all statuses are Verified or Implementation, phase must be Stabilization or higher
        let all_done = statuses.iter().all(|s| *s == SpecificationStatus::Verified || *s == SpecificationStatus::Implementation || *s == SpecificationStatus::Deprecated);
        if all_done && statuses.iter().any(|s| *s != SpecificationStatus::Deprecated) {
            assert!(phase == ProjectPhase::Implementation || phase == ProjectPhase::Stabilization || phase == ProjectPhase::Idle);
        }
    }

    #[test]
    fn test_blueprint_status_invariants(statuses in prop::collection::vec(any_task_status(), 1..20)) {
        let status = StatusEngine::compute_blueprint_status(&statuses, None);

        // INVARIANT: If all tasks are Completed, blueprint must be Verified
        let all_completed = statuses.iter().all(|s| *s == TaskStatus::Completed || *s == TaskStatus::Deprecated);
        if all_completed && statuses.iter().any(|s| *s != TaskStatus::Deprecated) {
            assert_eq!(status, BlueprintStatus::Verified);
        }
    }

    #[test]
    fn test_identify_promotable_tasks_invariants(
        task_map in prop::collection::hash_map(".*", any::<ResolverTask>(), 0..10)
    ) {
        let promotable = DependencyResolver::identify_promotable_tasks(&task_map);

        for id in promotable {
            let task = task_map.get(&id).unwrap();
            // INVARIANT: Promotable tasks must be Pending
            assert_eq!(task.status, TaskStatus::Pending);

            // INVARIANT: All dependencies must be Completed or Deprecated
            for dep_id in &task.depends_on {
                // DependencyResolver::resolve_dependency is used internally, but for proptests
                // we assume simple ID matches for basic invariants.
                if let Some(dep) = task_map.get(dep_id) {
                    assert!(dep.status == TaskStatus::Completed || dep.status == TaskStatus::Deprecated);
                }
            }
        }
    }
}

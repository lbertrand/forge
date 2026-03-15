use proptest::prelude::*;
use crate::pure::graph_solver::*;
use crate::pure::task_machine::{BlueprintStatus, ProjectPhase, TaskStatus};

// Custom strategies for status types
fn any_blueprint_status() -> impl Strategy<Value = BlueprintStatus> {
    prop_oneof![
        Just(BlueprintStatus::Draft),
        Just(BlueprintStatus::Proposed),
        Just(BlueprintStatus::Approved),
        Just(BlueprintStatus::Implementation),
        Just(BlueprintStatus::Verified),
        Just(BlueprintStatus::Deprecated),
    ]
}

fn any_task_status() -> impl Strategy<Value = TaskStatus> {
    prop_oneof![
        Just(TaskStatus::Pending),
        Just(TaskStatus::Ready),
        Just(TaskStatus::InProgress),
        Just(TaskStatus::Review),
        Just(TaskStatus::Completed),
        Just(TaskStatus::Stuck),
        Just(TaskStatus::Deprecated),
        Just(TaskStatus::DeadLetter),
    ]
}

proptest! {
    #[test]
    fn test_project_phase_invariants(statuses in prop::collection::vec(any_blueprint_status(), 1..20)) {
        let phase = StatusEngine::compute_project_phase(&statuses);
        
        // INVARIANT: If all statuses are Verified or Implementation, phase must be Review or higher
        let all_done = statuses.iter().all(|s| *s == BlueprintStatus::Verified || *s == BlueprintStatus::Implementation || *s == BlueprintStatus::Deprecated);
        if all_done && statuses.iter().any(|s| *s != BlueprintStatus::Deprecated) {
            assert!(phase == ProjectPhase::Review || phase == ProjectPhase::Stabilization || phase == ProjectPhase::Idle);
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
        task_map in prop::collection::hash_map(".*", any::<crate::registry::Task>(), 0..10)
    ) {
        let promotable = DependencyResolver::identify_promotable_tasks(&task_map);
        
        for id in promotable {
            let task = task_map.get(&id).unwrap();
            // INVARIANT: Promotable tasks must be Pending
            assert_eq!(task.status, TaskStatus::Pending);
            
            // INVARIANT: All dependencies must be Completed or Deprecated
            for dep_id in &task.depends_on {
                if let Some(dep) = task_map.get(dep_id) {
                    assert!(dep.status == TaskStatus::Completed || dep.status == TaskStatus::Deprecated);
                }
            }
        }
    }
}

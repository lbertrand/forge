use super::*;
use crate::pure::task_machine::{BlueprintStatus, ProjectPhase, TaskStatus, SpecificationStatus};

#[kani::proof]
fn prove_compute_project_phase_no_panic() {
    let statuses: [SpecificationStatus; 5] = kani::any();
    let _ = StatusEngine::compute_project_phase(&statuses);
}

#[kani::proof]
fn prove_compute_blueprint_status_no_panic() {
    let statuses: [TaskStatus; 5] = kani::any();
    let manual: Option<BlueprintStatus> = kani::any();
    let _ = StatusEngine::compute_blueprint_status(&statuses, manual);
}

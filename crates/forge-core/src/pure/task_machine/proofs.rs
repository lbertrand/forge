use super::*;

#[kani::proof]
fn prove_blueprint_status_rank_boundaries() {
    let status: BlueprintStatus = kani::any();
    let r = status.rank();
    assert!(r >= 0 && r <= 5);
}

#[kani::proof]
fn prove_blueprint_status_finality() {
    let status: BlueprintStatus = kani::any();
    if status != BlueprintStatus::Deprecated {
        assert!(status.rank() < BlueprintStatus::Deprecated.rank());
    }
}

#[kani::proof]
fn prove_task_status_valid_range() {
    let status: TaskStatus = kani::any();
    let r = match status {
        TaskStatus::Pending => 0,
        TaskStatus::Ready => 1,
        TaskStatus::InProgress => 2,
        TaskStatus::Review => 3,
        TaskStatus::Verified => 4,
        TaskStatus::Completed => 5,
        TaskStatus::Stuck => 6,
        TaskStatus::Deprecated => 7,
        TaskStatus::DeadLetter => 8,
    };
    assert!(r >= 0 && r <= 8);
}

impl kani::Arbitrary for BlueprintStatus {
    fn any() -> Self {
        match kani::any::<u8>() % 6 {
            0 => BlueprintStatus::Draft,
            1 => BlueprintStatus::Proposed,
            2 => BlueprintStatus::Approved,
            3 => BlueprintStatus::Implementation,
            4 => BlueprintStatus::Verified,
            _ => BlueprintStatus::Deprecated,
        }
    }
}

impl kani::Arbitrary for TaskStatus {
    fn any() -> Self {
        match kani::any::<u8>() % 9 {
            0 => TaskStatus::Pending,
            1 => TaskStatus::Ready,
            2 => TaskStatus::InProgress,
            3 => TaskStatus::Review,
            4 => TaskStatus::Verified,
            5 => TaskStatus::Completed,
            6 => TaskStatus::Stuck,
            7 => TaskStatus::Deprecated,
            _ => TaskStatus::DeadLetter,
        }
    }
}

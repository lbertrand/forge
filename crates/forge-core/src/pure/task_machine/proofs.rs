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
        TaskStatus::Proposed => 4,
        TaskStatus::Approved => 5,
        TaskStatus::Completed => 6,
        TaskStatus::Stuck => 7,
        TaskStatus::Deprecated => 8,
        TaskStatus::DeadLetter => 9,
    };
    assert!(r >= 0 && r <= 9);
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

impl kani::Arbitrary for SpecificationStatus {
    fn any() -> Self {
        match kani::any::<u8>() % 6 {
            0 => SpecificationStatus::Draft,
            1 => SpecificationStatus::Proposed,
            2 => SpecificationStatus::Approved,
            3 => SpecificationStatus::Implementation,
            4 => SpecificationStatus::Verified,
            _ => SpecificationStatus::Deprecated,
        }
    }
}

impl kani::Arbitrary for TaskStatus {
    fn any() -> Self {
        match kani::any::<u8>() % 10 {
            0 => TaskStatus::Pending,
            1 => TaskStatus::Ready,
            2 => TaskStatus::InProgress,
            3 => TaskStatus::Review,
            4 => TaskStatus::Proposed,
            5 => TaskStatus::Approved,
            6 => TaskStatus::Completed,
            7 => TaskStatus::Stuck,
            8 => TaskStatus::Deprecated,
            _ => TaskStatus::DeadLetter,
        }
    }
}

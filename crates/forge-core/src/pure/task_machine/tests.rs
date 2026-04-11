use super::*;

#[test]
fn test_status_display() {
    assert_eq!(TaskStatus::Pending.to_string(), "PENDING");
    assert_eq!(TaskStatus::Proposed.to_string(), "PROPOSED");
    assert_eq!(TaskStatus::Ready.to_string(), "READY");
    assert_eq!(TaskStatus::InProgress.to_string(), "IN_PROGRESS");
    assert_eq!(TaskStatus::Review.to_string(), "REVIEW");
    assert_eq!(TaskStatus::Verified.to_string(), "VERIFIED");
    assert_eq!(TaskStatus::Completed.to_string(), "COMPLETED");
    assert_eq!(TaskStatus::Stuck.to_string(), "STUCK");
    assert_eq!(TaskStatus::Deprecated.to_string(), "DEPRECATED");
    assert_eq!(TaskStatus::DeadLetter.to_string(), "DEAD-LETTER");

    assert_eq!(BlueprintStatus::Draft.to_string(), "DRAFT");
    assert_eq!(BlueprintStatus::Proposed.to_string(), "PROPOSED");
    assert_eq!(BlueprintStatus::Approved.to_string(), "APPROVED");
    assert_eq!(
        BlueprintStatus::Implementation.to_string(),
        "IMPLEMENTATION"
    );
    assert_eq!(BlueprintStatus::Verified.to_string(), "VERIFIED");
    assert_eq!(BlueprintStatus::Deprecated.to_string(), "DEPRECATED");

    assert_eq!(SpecificationStatus::Draft.to_string(), "DRAFT");
    assert_eq!(SpecificationStatus::Proposed.to_string(), "PROPOSED");
    assert_eq!(SpecificationStatus::Approved.to_string(), "APPROVED");
    assert_eq!(
        SpecificationStatus::Implementation.to_string(),
        "IMPLEMENTATION"
    );
    assert_eq!(SpecificationStatus::Verified.to_string(), "VERIFIED");
    assert_eq!(SpecificationStatus::Deprecated.to_string(), "DEPRECATED");

    assert_eq!(VisionStatus::Draft.to_string(), "DRAFT");
    assert_eq!(VisionStatus::Proposed.to_string(), "PROPOSED");
    assert_eq!(VisionStatus::Approved.to_string(), "APPROVED");

    assert_eq!(ProjectPhase::Bootstrapping.to_string(), "BOOTSTRAPPING");
    assert_eq!(ProjectPhase::Vision.to_string(), "VISION");
    assert_eq!(ProjectPhase::Planning.to_string(), "PLANNING");
    assert_eq!(ProjectPhase::Implementation.to_string(), "IMPLEMENTATION");
    assert_eq!(ProjectPhase::Review.to_string(), "REVIEW");
    assert_eq!(ProjectPhase::Stabilization.to_string(), "STABILIZATION");
    assert_eq!(ProjectPhase::Idle.to_string(), "IDLE");

    // Test rank/other methods if they exist
}

#[test]
fn test_project_phase_variants() {
    assert_eq!(ProjectPhase::Vision.to_string(), "VISION");
    assert_eq!(ProjectPhase::Stabilization.to_string(), "STABILIZATION");
}

#[test]
fn test_rankings() {
    assert_eq!(TaskStatus::Completed.rank(), 6);
    assert_eq!(TaskStatus::Stuck.rank(), -1);
    assert_eq!(TaskStatus::Deprecated.rank(), -2);
    assert_eq!(TaskStatus::DeadLetter.rank(), -3);

    assert_eq!(BlueprintStatus::Draft.rank(), 0);
    assert_eq!(BlueprintStatus::Proposed.rank(), 1);
    assert_eq!(BlueprintStatus::Approved.rank(), 2);
    assert_eq!(BlueprintStatus::Implementation.rank(), 3);
    assert_eq!(BlueprintStatus::Verified.rank(), 4);
    assert_eq!(BlueprintStatus::Deprecated.rank(), 5);

    assert_eq!(SpecificationStatus::Draft.rank(), 0);
    assert_eq!(SpecificationStatus::Proposed.rank(), 1);
    assert_eq!(SpecificationStatus::Approved.rank(), 2);
    assert_eq!(SpecificationStatus::Implementation.rank(), 3);
    assert_eq!(SpecificationStatus::Verified.rank(), 4);
    assert_eq!(SpecificationStatus::Deprecated.rank(), 5);
}

#[test]
fn test_agent_role_display() {
    assert_eq!(AgentRole::Foreman.to_string(), "FOREMAN");
    assert_eq!(AgentRole::Smith.to_string(), "SMITH");
    assert_eq!(AgentRole::Inspector.to_string(), "INSPECTOR");
    assert_eq!(AgentRole::Auditor.to_string(), "AUDITOR");
    assert_eq!(AgentRole::Analyst.to_string(), "ANALYST");
    assert_eq!(AgentRole::Planner.to_string(), "PLANNER");
    assert_eq!(AgentRole::Chief.to_string(), "CHIEF");
}

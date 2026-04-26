use super::*;

#[test]
fn test_status_display() {
    assert_eq!(TaskStatus::Pending.to_string(), "PENDING");
    assert_eq!(TaskStatus::Proposed.to_string(), "PROPOSED");
    assert_eq!(TaskStatus::Ready.to_string(), "READY");
    assert_eq!(TaskStatus::InProgress.to_string(), "IN_PROGRESS");
    assert_eq!(TaskStatus::Review.to_string(), "REVIEW");
    assert_eq!(TaskStatus::Approved.to_string(), "APPROVED");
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
}

#[test]
fn test_terminal_status() {
    assert!(TaskStatus::Completed.is_terminal());
    assert!(TaskStatus::Deprecated.is_terminal());
    assert!(TaskStatus::DeadLetter.is_terminal());
    assert!(!TaskStatus::Pending.is_terminal());
    assert!(!TaskStatus::Ready.is_terminal());

    assert!(!TaskStatus::Completed.is_not_terminal());
    assert!(TaskStatus::Pending.is_not_terminal());

    // Test from == to
    assert!(TaskMachine::is_transition_legal(
        TaskStatus::Pending,
        TaskStatus::Pending,
        None
    ));
}

#[test]
fn test_project_phase_variants() {
    assert_eq!(ProjectPhase::Vision.to_string(), "VISION");
    assert_eq!(ProjectPhase::Stabilization.to_string(), "STABILIZATION");
}

#[test]
fn test_rankings() {
    assert_eq!(TaskStatus::DeadLetter.rank(), -1);
    assert_eq!(TaskStatus::Stuck.rank(), 0);
    assert_eq!(TaskStatus::Pending.rank(), 1);
    assert_eq!(TaskStatus::Ready.rank(), 2);
    assert_eq!(TaskStatus::InProgress.rank(), 3);
    assert_eq!(TaskStatus::Review.rank(), 4);
    assert_eq!(TaskStatus::Proposed.rank(), 5);
    assert_eq!(TaskStatus::Approved.rank(), 6);
    assert_eq!(TaskStatus::Completed.rank(), 7);
    assert_eq!(TaskStatus::Deprecated.rank(), 8);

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
fn test_defaults_and_debug() {
    assert_eq!(TaskStatus::default(), TaskStatus::Pending);
    assert_eq!(VisionStatus::default(), VisionStatus::Draft);
    assert_eq!(BlueprintStatus::default(), BlueprintStatus::Draft);
    assert_eq!(SpecificationStatus::default(), SpecificationStatus::Draft);
    assert_eq!(ProjectPhase::default(), ProjectPhase::Bootstrapping);

    // Coverage for Debug implementation
    assert!(!format!("{:?}", TaskStatus::Pending).is_empty());
    assert!(!format!("{:?}", VisionStatus::Draft).is_empty());
    assert!(!format!("{:?}", BlueprintStatus::Draft).is_empty());
    assert!(!format!("{:?}", SpecificationStatus::Draft).is_empty());
    assert!(!format!("{:?}", ProjectPhase::Bootstrapping).is_empty());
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
    assert_eq!(AgentRole::Governor.to_string(), "GOVERNOR");

    // Debug coverage
    assert!(!format!("{:?}", AgentRole::Foreman).is_empty());
}

#[test]
fn test_pulse_phase_active_role_exhaustive() {
    use AgentRole::*;
    use PulsePhase::*;

    assert_eq!(Idle.active_role(), Foreman);
    assert_eq!(Implementation.active_role(), Smith);
    assert_eq!(Inspection.active_role(), Inspector);
    assert_eq!(Audit.active_role(), Auditor);
    assert_eq!(Review.active_role(), Chief);

    // Orchestrator/Pending phases
    assert_eq!(InspectionPending.active_role(), Foreman);
    assert_eq!(AuditPending.active_role(), Foreman);
    assert_eq!(ReviewPending.active_role(), Foreman);
    assert_eq!(ReworkRequired.active_role(), Foreman);

    // Proposed phase should be tied to the Chief (who proposed it) or Foreman
    assert_eq!(Proposed.active_role(), Chief);
}

#[test]
fn test_agent_role_permissions() {
    use AgentRole::*;

    // SMITH permissions
    assert!(Smith.is_tool_permitted("read_task"));
    assert!(Smith.is_tool_permitted("read_pulse"));
    assert!(Smith.is_tool_permitted("patch_pulse"));
    assert!(Smith.is_tool_permitted("read_specification"));
    assert!(Smith.is_tool_permitted("read_blueprint"));
    assert!(Smith.is_tool_permitted("append_audit"));
    assert!(Smith.is_tool_permitted("list_directory")); // System tool
    assert!(!Smith.is_tool_permitted("write_task"));
    assert!(!Smith.is_tool_permitted("transition_task"));

    // FOREMAN permissions
    assert!(Foreman.is_tool_permitted("read_task"));
    assert!(Foreman.is_tool_permitted("transition_task"));
    assert!(Foreman.is_tool_permitted("append_finding"));
    assert!(Foreman.is_tool_permitted("sync_facility"));
    assert!(!Foreman.is_tool_permitted("write_task"));

    // PLANNER permissions
    assert!(Planner.is_tool_permitted("write_task"));
    assert!(Planner.is_tool_permitted("patch_task"));
    assert!(Planner.is_tool_permitted("write_blueprint"));
    assert!(Planner.is_tool_permitted("write_specification"));
    assert!(Planner.is_tool_permitted("patch_manifest"));
    assert!(Planner.is_tool_permitted("read_task"));
    assert!(Planner.is_tool_permitted("read_pulse"));
    assert!(Planner.is_tool_permitted("patch_pulse"));
    assert!(Planner.is_tool_permitted("read_specification"));
    assert!(Planner.is_tool_permitted("read_blueprint"));
    assert!(Planner.is_tool_permitted("append_audit"));
    assert!(!Planner.is_tool_permitted("transition_task"));

    // GOVERNOR permissions
    assert!(Governor.is_tool_permitted("read_manifest"));
    assert!(Governor.is_tool_permitted("patch_manifest"));
    assert!(Governor.is_tool_permitted("transition_task"));
    assert!(Governor.is_tool_permitted("sync_facility"));
    assert!(!Governor.is_tool_permitted("write_task"));
}

#[test]
fn test_task_machine_transitions() {
    use AgentRole::*;
    use TaskStatus::*;

    // PENDING -> READY (Governor only)
    assert!(TaskMachine::is_transition_legal(
        Pending,
        Ready,
        Some(Governor)
    ));
    assert!(!TaskMachine::is_transition_legal(
        Pending,
        Ready,
        Some(Foreman)
    ));
    assert!(!TaskMachine::is_transition_legal(Pending, Ready, None));

    // READY -> IN_PROGRESS (Foreman only)
    assert!(TaskMachine::is_transition_legal(
        Ready,
        InProgress,
        Some(Foreman)
    ));
    assert!(!TaskMachine::is_transition_legal(
        Ready,
        InProgress,
        Some(Governor)
    ));
    assert!(!TaskMachine::is_transition_legal(Ready, InProgress, None));

    // IN_PROGRESS -> REVIEW (Foreman only)
    assert!(TaskMachine::is_transition_legal(
        InProgress,
        Review,
        Some(Foreman)
    ));
    assert!(!TaskMachine::is_transition_legal(
        InProgress,
        Review,
        Some(Governor)
    ));

    // IN_PROGRESS -> READY (Governor only - Recovery)
    assert!(TaskMachine::is_transition_legal(
        InProgress,
        Ready,
        Some(Governor)
    ));
    assert!(!TaskMachine::is_transition_legal(
        InProgress,
        Ready,
        Some(Foreman)
    ));

    // IN_PROGRESS -> STUCK (Governor only)
    assert!(TaskMachine::is_transition_legal(
        InProgress,
        Stuck,
        Some(Governor)
    ));
    assert!(!TaskMachine::is_transition_legal(
        InProgress,
        Stuck,
        Some(Foreman)
    ));

    // REVIEW -> PROPOSED (Chief only, PASS verdict)
    assert!(TaskMachine::is_transition_legal(
        Review,
        Proposed,
        Some(Chief)
    ));
    assert!(!TaskMachine::is_transition_legal(
        Review,
        Proposed,
        Some(Foreman)
    ));

    // REVIEW -> READY (Chief and Governor)
    assert!(TaskMachine::is_transition_legal(Review, Ready, Some(Chief)));
    assert!(TaskMachine::is_transition_legal(
        Review,
        Ready,
        Some(Governor)
    ));
    assert!(!TaskMachine::is_transition_legal(
        Review,
        Ready,
        Some(Foreman)
    ));

    // PROPOSED -> APPROVED (Governor only)
    assert!(TaskMachine::is_transition_legal(
        Proposed,
        Approved,
        Some(Governor)
    ));
    assert!(!TaskMachine::is_transition_legal(
        Proposed,
        Approved,
        Some(Chief)
    ));

    // DEAD-LETTER -> PROPOSED (Planner only)
    assert!(TaskMachine::is_transition_legal(
        DeadLetter,
        Proposed,
        Some(Planner)
    ));
    assert!(!TaskMachine::is_transition_legal(
        DeadLetter,
        Proposed,
        Some(Governor)
    ));

    // Any -> DEPRECATED (Governor/Planner only)
    assert!(TaskMachine::is_transition_legal(
        Pending,
        Deprecated,
        Some(Governor)
    ));
    assert!(TaskMachine::is_transition_legal(
        InProgress,
        Deprecated,
        Some(Planner)
    ));
    assert!(!TaskMachine::is_transition_legal(
        InProgress,
        Deprecated,
        Some(Foreman)
    ));

    // PROPOSED -> READY (Governor only - Rework)
    assert!(TaskMachine::is_transition_legal(
        Proposed,
        Ready,
        Some(Governor)
    ));

    // PROPOSED -> STUCK (Governor only)
    assert!(TaskMachine::is_transition_legal(
        Proposed,
        Stuck,
        Some(Governor)
    ));

    // STUCK -> READY (Governor only)
    assert!(TaskMachine::is_transition_legal(
        Stuck,
        Ready,
        Some(Governor)
    ));

    // STUCK -> DEAD-LETTER (Governor only)
    assert!(TaskMachine::is_transition_legal(
        Stuck,
        DeadLetter,
        Some(Governor)
    ));

    // DEAD-LETTER -> DEPRECATED (Governor only)
    assert!(TaskMachine::is_transition_legal(
        DeadLetter,
        Deprecated,
        Some(Governor)
    ));

    // Any -> DEPRECATED/DEAD-LETTER (Governor only)
    assert!(TaskMachine::is_transition_legal(
        Pending,
        Deprecated,
        Some(Governor)
    ));
    assert!(TaskMachine::is_transition_legal(
        InProgress,
        DeadLetter,
        Some(Governor)
    ));
    assert!(!TaskMachine::is_transition_legal(
        InProgress,
        Deprecated,
        Some(Foreman)
    ));
    assert!(!TaskMachine::is_transition_legal(
        InProgress,
        DeadLetter,
        Some(Foreman)
    ));

    // APPROVED -> COMPLETED (Governor only, usually forge merge)
    assert!(!TaskMachine::is_transition_legal(Approved, Completed, None));
    assert!(TaskMachine::is_transition_legal(
        Approved,
        Completed,
        Some(Governor)
    ));
    assert!(!TaskMachine::is_transition_legal(
        Approved,
        Completed,
        Some(Smith)
    ));

    // APPROVED -> PENDING (Governor only, enters production queue)
    assert!(TaskMachine::is_transition_legal(
        Approved,
        Pending,
        Some(Governor)
    ));
    assert!(!TaskMachine::is_transition_legal(
        Approved,
        Pending,
        Some(Smith)
    ));

    // Test some clearly illegal ones
    assert!(!TaskMachine::is_transition_legal(
        Pending,
        Completed,
        Some(Governor)
    ));
    assert!(!TaskMachine::is_transition_legal(
        Ready,
        Proposed,
        Some(Foreman)
    ));
    assert!(!TaskMachine::is_transition_legal(
        Review,
        InProgress,
        Some(Chief)
    ));

    // Test illegal with None role
    assert!(!TaskMachine::is_transition_legal(Pending, Ready, None));
    assert!(!TaskMachine::is_transition_legal(Ready, InProgress, None));
    assert!(!TaskMachine::is_transition_legal(InProgress, Review, None));
    assert!(!TaskMachine::is_transition_legal(Review, Proposed, None));

    // Test Governor/Planner escape hatches specifically
    assert!(TaskMachine::is_transition_legal(
        Pending,
        Deprecated,
        Some(Governor)
    ));
    assert!(TaskMachine::is_transition_legal(
        Pending,
        DeadLetter,
        Some(Planner)
    ));
    assert!(!TaskMachine::is_transition_legal(
        Pending,
        Completed,
        Some(Planner)
    ));
}

#[test]
fn test_pulse_machine_transitions() {
    use AgentRole::*;
    use PulsePhase::*;

    // Initial
    assert!(PulseMachine::is_phase_transition_legal(
        Idle,
        Implementation,
        Some(Foreman)
    ));
    assert!(!PulseMachine::is_phase_transition_legal(
        Idle,
        Implementation,
        Some(Smith)
    ));

    // Smith loop
    assert!(PulseMachine::is_phase_transition_legal(
        Implementation,
        InspectionPending,
        Some(Smith)
    ));
    assert!(PulseMachine::is_phase_transition_legal(
        InspectionPending,
        Inspection,
        Some(Foreman)
    ));
    assert!(!PulseMachine::is_phase_transition_legal(
        InspectionPending,
        Inspection,
        Some(Smith)
    ));

    // Inspector loop
    assert!(PulseMachine::is_phase_transition_legal(
        Inspection,
        AuditPending,
        Some(Inspector)
    ));
    assert!(PulseMachine::is_phase_transition_legal(
        Inspection,
        ReworkRequired,
        Some(Inspector)
    ));
    assert!(PulseMachine::is_phase_transition_legal(
        AuditPending,
        Audit,
        Some(Foreman)
    ));

    // Auditor loop
    assert!(PulseMachine::is_phase_transition_legal(
        Audit,
        ReviewPending,
        Some(Auditor)
    ));
    assert!(PulseMachine::is_phase_transition_legal(
        Audit,
        ReworkRequired,
        Some(Auditor)
    ));
    assert!(PulseMachine::is_phase_transition_legal(
        ReviewPending,
        Review,
        Some(Foreman)
    ));

    // Chief loop
    assert!(PulseMachine::is_phase_transition_legal(
        Review,
        Proposed,
        Some(Chief)
    ));
    assert!(PulseMachine::is_phase_transition_legal(
        Review,
        ReworkRequired,
        Some(Chief)
    ));

    // Rework loop
    assert!(PulseMachine::is_phase_transition_legal(
        ReworkRequired,
        Implementation,
        Some(Foreman)
    ));

    // Governor recovery
    assert!(PulseMachine::is_phase_transition_legal(
        Proposed,
        Idle,
        Some(Governor)
    ));
    assert!(PulseMachine::is_phase_transition_legal(
        Proposed,
        Implementation,
        Some(Governor)
    ));
    assert!(PulseMachine::is_phase_transition_legal(
        Proposed,
        ReworkRequired,
        Some(Governor)
    ));
    assert!(PulseMachine::is_phase_transition_legal(
        Review,
        Implementation,
        Some(Governor)
    ));

    // Test illegal with None role
    assert!(!PulseMachine::is_phase_transition_legal(Idle, Review, None));
    assert!(!PulseMachine::is_phase_transition_legal(
        Proposed,
        Audit,
        Some(Foreman)
    ));

    // Identity transition (Coverage for L72)
    assert!(PulseMachine::is_phase_transition_legal(
        Implementation,
        Implementation,
        None
    ));
}

#[test]
fn test_pulse_phase_display() {
    use PulsePhase::*;
    assert_eq!(Idle.to_string(), "IDLE");
    assert_eq!(Implementation.to_string(), "IMPLEMENTATION");
    assert_eq!(InspectionPending.to_string(), "INSPECTION_PENDING");
    assert_eq!(Inspection.to_string(), "INSPECTION");
    assert_eq!(AuditPending.to_string(), "AUDIT_PENDING");
    assert_eq!(Audit.to_string(), "AUDIT");
    assert_eq!(ReviewPending.to_string(), "REVIEW_PENDING");
    assert_eq!(Review.to_string(), "REVIEW");
    assert_eq!(ReworkRequired.to_string(), "REWORK_REQUIRED");
    assert_eq!(Proposed.to_string(), "PROPOSED");
}

#[test]
fn test_pulse_machine_transitions_standard() {
    use AgentRole::*;
    use PulsePhase::*;

    // Initial state
    assert!(PulseMachine::is_phase_transition_legal(Idle, Implementation, Some(Foreman)));
    assert!(!PulseMachine::is_phase_transition_legal(Idle, Implementation, Some(Smith)));

    // Smith loop
    assert!(PulseMachine::is_phase_transition_legal(Implementation, InspectionPending, Some(Smith)));
    assert!(!PulseMachine::is_phase_transition_legal(Implementation, InspectionPending, Some(Foreman)));
    assert!(PulseMachine::is_phase_transition_legal(InspectionPending, Inspection, Some(Foreman)));

    // Inspector loop
    assert!(PulseMachine::is_phase_transition_legal(Inspection, AuditPending, Some(Inspector)));
    assert!(PulseMachine::is_phase_transition_legal(Inspection, ReworkRequired, Some(Inspector)));
    assert!(PulseMachine::is_phase_transition_legal(AuditPending, Audit, Some(Foreman)));

    // Auditor loop
    assert!(PulseMachine::is_phase_transition_legal(Audit, ReviewPending, Some(Auditor)));
    assert!(PulseMachine::is_phase_transition_legal(Audit, ReworkRequired, Some(Auditor)));
    assert!(PulseMachine::is_phase_transition_legal(ReviewPending, Review, Some(Foreman)));

    // Chief loop
    assert!(PulseMachine::is_phase_transition_legal(Review, Proposed, Some(Chief)));
    assert!(PulseMachine::is_phase_transition_legal(Review, ReworkRequired, Some(Chief)));

    // Rework loop
    assert!(PulseMachine::is_phase_transition_legal(ReworkRequired, Implementation, Some(Foreman)));

    // Recovery/Reset (Governor only)
    assert!(PulseMachine::is_phase_transition_legal(Audit, Idle, Some(Governor)));
    assert!(PulseMachine::is_phase_transition_legal(Audit, Implementation, Some(Governor)));
    assert!(!PulseMachine::is_phase_transition_legal(Audit, Idle, Some(Foreman)));
}

#[test]
fn test_pulse_machine_foreman_recovery() {
    use AgentRole::*;
    use PulsePhase::*;

    // Allow Foreman to transition from pending phases to ReworkRequired
    assert!(PulseMachine::is_phase_transition_legal(InspectionPending, ReworkRequired, Some(Foreman)));
    assert!(PulseMachine::is_phase_transition_legal(AuditPending, ReworkRequired, Some(Foreman)));
    assert!(PulseMachine::is_phase_transition_legal(ReviewPending, ReworkRequired, Some(Foreman)));

    // Smith/Inspector/etc should NOT be able to do this
    assert!(!PulseMachine::is_phase_transition_legal(InspectionPending, ReworkRequired, Some(Smith)));
    assert!(!PulseMachine::is_phase_transition_legal(AuditPending, ReworkRequired, Some(Inspector)));
}

#[test]
fn test_pulse_machine_none_role_compat() {
    use PulsePhase::*;
    // Any transition should be allowed if role is None
    assert!(PulseMachine::is_phase_transition_legal(Audit, Implementation, None));
    assert!(PulseMachine::is_phase_transition_legal(Idle, Review, None));
}

#[test]
fn test_task_machine_review_to_approved() {
    use AgentRole::*;
    use TaskStatus::*;
    assert!(TaskMachine::is_transition_legal(Review, Approved, Some(Chief)));
    assert!(!TaskMachine::is_transition_legal(Review, Approved, Some(Foreman)));
}

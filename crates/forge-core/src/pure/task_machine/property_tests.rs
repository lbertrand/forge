use super::*;
use proptest::prelude::*;

impl proptest::arbitrary::Arbitrary for AgentRole {
    type Parameters = ();
    type Strategy = proptest::strategy::BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
        prop_oneof![
            Just(AgentRole::Foreman),
            Just(AgentRole::Smith),
            Just(AgentRole::Inspector),
            Just(AgentRole::Auditor),
            Just(AgentRole::Analyst),
            Just(AgentRole::Planner),
            Just(AgentRole::Chief),
            Just(AgentRole::Governor),
            Just(AgentRole::Integrator),
        ]
        .boxed()
    }
}

impl Arbitrary for TaskStatus {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
        prop_oneof![
            Just(TaskStatus::Pending),
            Just(TaskStatus::Ready),
            Just(TaskStatus::InProgress),
            Just(TaskStatus::Review),
            Just(TaskStatus::Proposed),
            Just(TaskStatus::Approved),
            Just(TaskStatus::Approved),
            Just(TaskStatus::Completed),
            Just(TaskStatus::Stuck),
            Just(TaskStatus::Deprecated),
            Just(TaskStatus::DeadLetter),
        ]
        .boxed()
    }
}

impl Arbitrary for ProjectPhase {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
        prop_oneof![
            Just(ProjectPhase::Bootstrapping),
            Just(ProjectPhase::Planning),
            Just(ProjectPhase::Implementation),
        ]
        .boxed()
    }
}

impl Arbitrary for BlueprintStatus {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
        prop_oneof![
            Just(BlueprintStatus::Draft),
            Just(BlueprintStatus::Proposed),
            Just(BlueprintStatus::Approved),
            Just(BlueprintStatus::Implementation),
            Just(BlueprintStatus::Verified),
            Just(BlueprintStatus::Deprecated),
        ]
        .boxed()
    }
}

impl Arbitrary for SpecificationStatus {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
        prop_oneof![
            Just(SpecificationStatus::Draft),
            Just(SpecificationStatus::Proposed),
            Just(SpecificationStatus::Approved),
            Just(SpecificationStatus::Implementation),
            Just(SpecificationStatus::Verified),
            Just(SpecificationStatus::Deprecated),
        ]
        .boxed()
    }
}

impl Arbitrary for PulsePhase {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
        prop_oneof![
            Just(PulsePhase::Idle),
            Just(PulsePhase::Implementation),
            Just(PulsePhase::InspectionPending),
            Just(PulsePhase::Inspection),
            Just(PulsePhase::AuditPending),
            Just(PulsePhase::Audit),
            Just(PulsePhase::ReviewPending),
            Just(PulsePhase::Review),
            Just(PulsePhase::ReworkRequired),
            Just(PulsePhase::Proposed),
        ]
        .boxed()
    }
}

impl Arbitrary for VisionStatus {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
        prop_oneof![
            Just(VisionStatus::Draft),
            Just(VisionStatus::Proposed),
            Just(VisionStatus::Approved),
        ]
        .boxed()
    }
}

proptest! {
    #[test]
    fn test_task_status_serialization_roundtrip(status in any::<TaskStatus>()) {
        let serialized = serde_json::to_string(&status).unwrap();
        let deserialized: TaskStatus = serde_json::from_str(&serialized).unwrap();
        assert_eq!(status, deserialized);
    }

    #[test]
    fn test_blueprint_status_serialization_roundtrip(status in any::<BlueprintStatus>()) {
        let serialized = serde_json::to_string(&status).unwrap();
        let deserialized: BlueprintStatus = serde_json::from_str(&serialized).unwrap();
        assert_eq!(status, deserialized);
    }

    #[test]
    fn test_agent_role_serialization_roundtrip(role in any::<AgentRole>()) {
        let serialized = serde_json::to_string(&role).unwrap();
        let deserialized: AgentRole = serde_json::from_str(&serialized).unwrap();
        assert_eq!(role, deserialized);
    }

    #[test]
    fn test_task_machine_identity_always_legal(status in any::<TaskStatus>(), role in any::<Option<AgentRole>>()) {
        assert!(TaskMachine::is_transition_legal(status, status, role));
    }

    #[test]
    fn test_pulse_machine_identity_always_legal(phase in any::<PulsePhase>(), role in any::<Option<AgentRole>>()) {
        assert!(PulseMachine::is_phase_transition_legal(phase, phase, role));
    }

    #[test]
    fn test_task_machine_transitions_no_panic(from in any::<TaskStatus>(), to in any::<TaskStatus>(), role in any::<Option<AgentRole>>()) {
        // Only asserting that no input combination panics.
        let _ = TaskMachine::is_transition_legal(from, to, role);
    }

    #[test]
    fn test_pulse_machine_transitions_no_panic(from in any::<PulsePhase>(), to in any::<PulsePhase>(), role in any::<Option<AgentRole>>()) {
        // Only asserting that no input combination panics.
        let _ = PulseMachine::is_phase_transition_legal(from, to, role);
    }
}

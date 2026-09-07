use super::*;
use crate::pure::task_machine::{AgentRole, PulsePhase, TaskMachine, TaskStatus};
use serde_json::json;
use tempfile::tempdir;

mod when_validating_schema_with_additional_properties {
    use super::*;

    #[test]
    fn should_fail_strict_validation_but_succeed_in_lax_mode() {
        let temp = tempdir().unwrap();
        let schema_dir = temp.path();

        // Write a schema with additionalProperties: false
        let task_schema = json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["id"],
            "properties": {
                "id": { "type": "string" }
            }
        });
        std::fs::write(schema_dir.join("task.json"), task_schema.to_string()).unwrap();

        let validator = SchemaValidator::new(schema_dir);

        let data_with_unknown = json!({
            "id": "T01",
            "unknown_field": "some value"
        });

        // Strict validation should fail
        assert!(validator.validate("task", &data_with_unknown).is_err());

        // Lax validation should succeed
        validator
            .validate_lax("task", &data_with_unknown)
            .expect("Lax validation should succeed");
    }
}

mod when_validating_pulse_schema {
    use super::*;

    #[test]
    fn should_fail_strict_validation_but_succeed_in_lax_mode() {
        let temp = tempdir().unwrap();
        let schema_dir = temp.path();

        // Pulse schema usually allows additional properties, but we'll test with a strict one
        let pulse_schema = json!({
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "context": { "type": "object" }
            }
        });
        std::fs::write(schema_dir.join("pulse.json"), pulse_schema.to_string()).unwrap();

        let validator = SchemaValidator::new(schema_dir);

        let pulse_with_unknown = json!({
            "context": {},
            "unknown_field": "should be allowed in lax mode"
        });

        // Should fail strict
        assert!(validator.validate("pulse", &pulse_with_unknown).is_err());

        // Should succeed lax
        validator
            .validate_lax("pulse", &pulse_with_unknown)
            .expect("Lax validation should succeed for pulse.json");
    }
}

mod when_evaluating_task_machine_transitions {
    use super::*;

    #[test]
    fn should_allow_governor_recovery_transitions_and_reject_for_other_roles() {
        use AgentRole::*;
        use TaskStatus::*;

        // Verify recovery transitions as mandated by T10
        assert!(TaskMachine::is_transition_legal(
            Stuck,
            Ready,
            Some(Governor)
        ));
        assert!(TaskMachine::is_transition_legal(
            Stuck,
            InProgress,
            Some(Governor)
        ));
        assert!(TaskMachine::is_transition_legal(
            Proposed,
            InProgress,
            Some(Governor)
        ));

        // Verify Foreman can unblock Stuck tasks, while Smith cannot
        assert!(TaskMachine::is_transition_legal(
            Stuck,
            Ready,
            Some(Foreman)
        ));
        assert!(!TaskMachine::is_transition_legal(
            Stuck,
            InProgress,
            Some(Smith)
        ));
    }
}

mod when_deriving_pulse_phase_roles {
    use super::*;

    #[test]
    fn should_resolve_correct_agent_role_for_each_pulse_phase() {
        assert_eq!(PulsePhase::Implementation.active_role(), AgentRole::Smith);
        assert_eq!(PulsePhase::Inspection.active_role(), AgentRole::Inspector);
        assert_eq!(PulsePhase::Audit.active_role(), AgentRole::Auditor);
        assert_eq!(PulsePhase::Review.active_role(), AgentRole::Chief);
        assert_eq!(PulsePhase::Idle.active_role(), AgentRole::Foreman);

        // Pending/Intermediate phases route directly to their active verification/review roles
        assert_eq!(
            PulsePhase::InspectionPending.active_role(),
            AgentRole::Inspector
        );
        assert_eq!(PulsePhase::AuditPending.active_role(), AgentRole::Auditor);
        assert_eq!(PulsePhase::ReviewPending.active_role(), AgentRole::Foreman);
        assert_eq!(PulsePhase::ReworkRequired.active_role(), AgentRole::Smith);
        assert_eq!(PulsePhase::Proposed.active_role(), AgentRole::Chief);
    }
}

mod when_evaluating_pulse_machine_transitions {
    use super::*;

    #[test]
    fn should_allow_governor_and_chief_transitions_for_rework_loops() {
        use crate::pure::task_machine::PulseMachine;
        use AgentRole::*;
        use PulsePhase::*;

        // GIVEN the Director rejects a proposal WHEN the Governor processes the rejection
        // THEN it transitions the phase to REWORK_REQUIRED.
        // (Simulating the Governor's ability to force transition to ReworkRequired or Implementation)

        assert!(PulseMachine::is_phase_transition_legal(
            Review,
            ReworkRequired,
            Some(Chief)
        ));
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
            ReworkRequired,
            InspectionPending,
            Some(Smith)
        ));
        assert!(PulseMachine::is_phase_transition_legal(
            ReworkRequired,
            Implementation,
            Some(Smith)
        ));
    }
}

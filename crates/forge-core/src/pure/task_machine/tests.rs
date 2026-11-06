use super::*;

#[cfg(test)]
mod suite {
    use super::*;

    mod when_handling_task_status {
        use super::*;
        use std::str::FromStr;

        #[test]
        fn should_format_display_string_correctly() {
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
        }

        #[test]
        fn should_parse_from_string_correctly() {
            assert_eq!(
                TaskStatus::from_str("PENDING").unwrap(),
                TaskStatus::Pending
            );
            assert_eq!(TaskStatus::from_str("READY").unwrap(), TaskStatus::Ready);
            assert_eq!(
                TaskStatus::from_str("IN_PROGRESS").unwrap(),
                TaskStatus::InProgress
            );
            assert_eq!(TaskStatus::from_str("REVIEW").unwrap(), TaskStatus::Review);
            assert_eq!(
                TaskStatus::from_str("PROPOSED").unwrap(),
                TaskStatus::Proposed
            );
            assert_eq!(
                TaskStatus::from_str("APPROVED").unwrap(),
                TaskStatus::Approved
            );
            assert_eq!(
                TaskStatus::from_str("COMPLETED").unwrap(),
                TaskStatus::Completed
            );
            assert_eq!(TaskStatus::from_str("STUCK").unwrap(), TaskStatus::Stuck);
            assert_eq!(
                TaskStatus::from_str("DEPRECATED").unwrap(),
                TaskStatus::Deprecated
            );
            assert_eq!(
                TaskStatus::from_str("DEAD-LETTER").unwrap(),
                TaskStatus::DeadLetter
            );
            assert!(TaskStatus::from_str("INVALID").is_err());
        }

        #[test]
        fn should_classify_terminal_and_non_terminal_correctly() {
            assert!(TaskStatus::Completed.is_terminal());
            assert!(TaskStatus::Deprecated.is_terminal());
            assert!(TaskStatus::DeadLetter.is_terminal());
            assert!(!TaskStatus::Pending.is_terminal());
            assert!(!TaskStatus::Ready.is_terminal());

            assert!(!TaskStatus::Completed.is_not_terminal());
            assert!(TaskStatus::Pending.is_not_terminal());
        }

        #[test]
        fn should_rank_correctly_for_progression() {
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
        }

        #[test]
        fn should_have_default_and_debug_implementations() {
            assert_eq!(TaskStatus::default(), TaskStatus::Pending);
            assert!(!format!("{:?}", TaskStatus::Pending).is_empty());
        }
    }

    mod when_handling_blueprint_and_specification_status {
        use super::*;

        #[test]
        fn should_format_blueprint_display_string_correctly() {
            assert_eq!(BlueprintStatus::Draft.to_string(), "DRAFT");
            assert_eq!(BlueprintStatus::Proposed.to_string(), "PROPOSED");
            assert_eq!(BlueprintStatus::Approved.to_string(), "APPROVED");
            assert_eq!(
                BlueprintStatus::Implementation.to_string(),
                "IMPLEMENTATION"
            );
            assert_eq!(BlueprintStatus::Verified.to_string(), "VERIFIED");
            assert_eq!(BlueprintStatus::Deprecated.to_string(), "DEPRECATED");
        }

        #[test]
        fn should_format_specification_display_string_correctly() {
            assert_eq!(SpecificationStatus::Draft.to_string(), "DRAFT");
            assert_eq!(SpecificationStatus::Proposed.to_string(), "PROPOSED");
            assert_eq!(SpecificationStatus::Approved.to_string(), "APPROVED");
            assert_eq!(
                SpecificationStatus::Implementation.to_string(),
                "IMPLEMENTATION"
            );
            assert_eq!(SpecificationStatus::Verified.to_string(), "VERIFIED");
            assert_eq!(SpecificationStatus::Deprecated.to_string(), "DEPRECATED");
        }

        #[test]
        fn should_rank_correctly_for_progression() {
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
        fn should_have_default_and_debug_implementations() {
            assert_eq!(BlueprintStatus::default(), BlueprintStatus::Draft);
            assert_eq!(SpecificationStatus::default(), SpecificationStatus::Draft);
            assert!(!format!("{:?}", BlueprintStatus::Draft).is_empty());
            assert!(!format!("{:?}", SpecificationStatus::Draft).is_empty());
        }
    }

    mod when_handling_vision_status_and_project_phase {
        use super::*;

        #[test]
        fn should_format_display_string_correctly() {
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
        fn should_have_default_and_debug_implementations() {
            assert_eq!(VisionStatus::default(), VisionStatus::Draft);
            assert_eq!(ProjectPhase::default(), ProjectPhase::Bootstrapping);
            assert!(!format!("{:?}", VisionStatus::Draft).is_empty());
            assert!(!format!("{:?}", ProjectPhase::Bootstrapping).is_empty());
        }
    }

    mod when_handling_pulse_phase {
        use super::*;

        #[test]
        fn should_format_display_string_correctly() {
            assert_eq!(PulsePhase::Idle.to_string(), "IDLE");
            assert_eq!(PulsePhase::Implementation.to_string(), "IMPLEMENTATION");
            assert_eq!(
                PulsePhase::InspectionPending.to_string(),
                "INSPECTION_PENDING"
            );
            assert_eq!(PulsePhase::Inspection.to_string(), "INSPECTION");
            assert_eq!(PulsePhase::AuditPending.to_string(), "AUDIT_PENDING");
            assert_eq!(PulsePhase::Audit.to_string(), "AUDIT");
            assert_eq!(PulsePhase::ReviewPending.to_string(), "REVIEW_PENDING");
            assert_eq!(PulsePhase::Review.to_string(), "REVIEW");
            assert_eq!(PulsePhase::ReworkRequired.to_string(), "REWORK_REQUIRED");
            assert_eq!(PulsePhase::Proposed.to_string(), "PROPOSED");
        }

        #[test]
        fn should_parse_from_string_correctly() {
            use std::str::FromStr;
            assert_eq!(PulsePhase::from_str("IDLE").unwrap(), PulsePhase::Idle);
            assert_eq!(
                PulsePhase::from_str("IMPLEMENTATION").unwrap(),
                PulsePhase::Implementation
            );
            assert_eq!(
                PulsePhase::from_str("INSPECTION_PENDING").unwrap(),
                PulsePhase::InspectionPending
            );
            assert_eq!(
                PulsePhase::from_str("INSPECTION").unwrap(),
                PulsePhase::Inspection
            );
            assert_eq!(
                PulsePhase::from_str("AUDIT_PENDING").unwrap(),
                PulsePhase::AuditPending
            );
            assert_eq!(PulsePhase::from_str("AUDIT").unwrap(), PulsePhase::Audit);
            assert_eq!(
                PulsePhase::from_str("REVIEW_PENDING").unwrap(),
                PulsePhase::ReviewPending
            );
            assert_eq!(PulsePhase::from_str("REVIEW").unwrap(), PulsePhase::Review);
            assert_eq!(
                PulsePhase::from_str("REWORK_REQUIRED").unwrap(),
                PulsePhase::ReworkRequired
            );
            assert_eq!(
                PulsePhase::from_str("PROPOSED").unwrap(),
                PulsePhase::Proposed
            );
            assert!(PulsePhase::from_str("INVALID").is_err());
        }
    }

    mod when_handling_agent_roles_and_permissions {
        use super::*;

        #[test]
        fn should_format_display_string_correctly() {
            assert_eq!(AgentRole::Foreman.to_string(), "FOREMAN");
            assert_eq!(AgentRole::Smith.to_string(), "SMITH");
            assert_eq!(AgentRole::Inspector.to_string(), "INSPECTOR");
            assert_eq!(AgentRole::Auditor.to_string(), "AUDITOR");
            assert_eq!(AgentRole::Analyst.to_string(), "ANALYST");
            assert_eq!(AgentRole::Planner.to_string(), "PLANNER");
            assert_eq!(AgentRole::Chief.to_string(), "CHIEF");
            assert_eq!(AgentRole::Governor.to_string(), "GOVERNOR");
            assert_eq!(AgentRole::Integrator.to_string(), "INTEGRATOR");

            assert!(!format!("{:?}", AgentRole::Foreman).is_empty());
        }

        #[test]
        fn should_parse_from_string_correctly() {
            use std::str::FromStr;
            assert_eq!(AgentRole::from_str("FOREMAN").unwrap(), AgentRole::Foreman);
            assert_eq!(AgentRole::from_str("SMITH").unwrap(), AgentRole::Smith);
            assert_eq!(
                AgentRole::from_str("INSPECTOR").unwrap(),
                AgentRole::Inspector
            );
            assert_eq!(AgentRole::from_str("AUDITOR").unwrap(), AgentRole::Auditor);
            assert_eq!(AgentRole::from_str("ANALYST").unwrap(), AgentRole::Analyst);
            assert_eq!(AgentRole::from_str("PLANNER").unwrap(), AgentRole::Planner);
            assert_eq!(AgentRole::from_str("CHIEF").unwrap(), AgentRole::Chief);
            assert_eq!(
                AgentRole::from_str("GOVERNOR").unwrap(),
                AgentRole::Governor
            );
            assert_eq!(
                AgentRole::from_str("INTEGRATOR").unwrap(),
                AgentRole::Integrator
            );
            assert!(AgentRole::from_str("INVALID").is_err());
        }

        #[test]
        fn should_allow_only_permitted_tools() {
            use AgentRole::*;

            // SMITH permissions
            assert!(Smith.is_tool_permitted("read_task_definition"));
            assert!(Smith.is_tool_permitted("read_pulse"));
            assert!(Smith.is_tool_permitted("patch_pulse"));
            assert!(Smith.is_tool_permitted("read_specification"));
            assert!(Smith.is_tool_permitted("read_blueprint"));
            assert!(Smith.is_tool_permitted("append_audit"));
            assert!(Smith.is_tool_permitted("list_directory"));
            assert!(!Smith.is_tool_permitted("write_task_definition"));
            assert!(!Smith.is_tool_permitted("transition_task"));

            // FOREMAN permissions
            assert!(Foreman.is_tool_permitted("read_task_definition"));
            assert!(Foreman.is_tool_permitted("transition_task"));
            assert!(Foreman.is_tool_permitted("append_finding"));
            assert!(!Foreman.is_tool_permitted("sync_facility"));
            assert!(!Foreman.is_tool_permitted("write_task_definition"));

            // PLANNER permissions
            assert!(Planner.is_tool_permitted("write_task_definition"));
            assert!(Planner.is_tool_permitted("read_task_definition"));
            assert!(Planner.is_tool_permitted("write_blueprint"));
            assert!(Planner.is_tool_permitted("write_specification"));
            assert!(Planner.is_tool_permitted("patch_manifest"));
            assert!(Planner.is_tool_permitted("read_pulse"));
            assert!(Planner.is_tool_permitted("patch_pulse"));
            assert!(Planner.is_tool_permitted("read_specification"));
            assert!(Planner.is_tool_permitted("read_blueprint"));
            assert!(Planner.is_tool_permitted("append_audit"));
            assert!(Planner.is_tool_permitted("transition_task"));

            // GOVERNOR permissions
            assert!(Governor.is_tool_permitted("read_manifest"));
            assert!(Governor.is_tool_permitted("patch_manifest"));
            assert!(Governor.is_tool_permitted("transition_task"));
            assert!(!Governor.is_tool_permitted("sync_facility"));
            assert!(!Governor.is_tool_permitted("write_task_definition"));

            // INTEGRATOR permissions
            assert!(Integrator.is_tool_permitted("read_task_definition"));
            assert!(Integrator.is_tool_permitted("read_pulse"));
            assert!(Integrator.is_tool_permitted("patch_pulse"));
            assert!(Integrator.is_tool_permitted("transition_pulse_phase"));
            assert!(Integrator.is_tool_permitted("transition_task"));
            assert!(Integrator.is_tool_permitted("read_specification"));
            assert!(Integrator.is_tool_permitted("read_blueprint"));
            assert!(Integrator.is_tool_permitted("read_manifest"));
            assert!(Integrator.is_tool_permitted("patch_manifest"));
            assert!(!Integrator.is_tool_permitted("sync_facility"));
            assert!(Integrator.is_tool_permitted("run_shell_command"));
            assert!(Integrator.is_tool_permitted("list_directory"));
            assert!(Integrator.is_tool_permitted("read_file"));
            assert!(Integrator.is_tool_permitted("grep_search"));
            assert!(Integrator.is_tool_permitted("glob"));
            assert!(!Integrator.is_tool_permitted("write_specification"));
            assert!(!Integrator.is_tool_permitted("write_task_definition"));
        }
    }

    mod when_transitioning_tasks {
        use super::*;

        #[test]
        fn should_allow_self_transition_unconditionally() {
            assert!(TaskMachine::is_transition_legal(
                TaskStatus::Pending,
                TaskStatus::Pending,
                None
            ));
        }

        #[test]
        fn should_validate_standard_role_based_transitions() {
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
            assert!(TaskMachine::is_transition_legal(
                Ready,
                Review,
                Some(Foreman)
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

            // IN_PROGRESS -> STUCK (Governor and Foreman)
            assert!(TaskMachine::is_transition_legal(
                InProgress,
                Stuck,
                Some(Governor)
            ));
            assert!(TaskMachine::is_transition_legal(
                InProgress,
                Stuck,
                Some(Foreman)
            ));

            // REVIEW -> APPROVED (Chief no longer allowed, RE-38)
            assert!(!TaskMachine::is_transition_legal(
                Review,
                Approved,
                Some(Chief)
            ));
            assert!(!TaskMachine::is_transition_legal(
                Review,
                Approved,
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

            // REVIEW/IN_PROGRESS/READY -> PROPOSED (Chief only)
            assert!(TaskMachine::is_transition_legal(
                Review,
                Proposed,
                Some(Chief)
            ));
            assert!(TaskMachine::is_transition_legal(
                InProgress,
                Proposed,
                Some(Chief)
            ));
            assert!(TaskMachine::is_transition_legal(
                Ready,
                Proposed,
                Some(Chief)
            ));
            assert!(!TaskMachine::is_transition_legal(
                Ready,
                Proposed,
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

            // PROPOSED -> READY (Governor only - Rework)
            assert!(TaskMachine::is_transition_legal(
                Proposed,
                Ready,
                Some(Governor)
            ));

            // PROPOSED -> STUCK (Governor and Foreman)
            assert!(TaskMachine::is_transition_legal(
                Proposed,
                Stuck,
                Some(Governor)
            ));
            assert!(TaskMachine::is_transition_legal(
                Proposed,
                Stuck,
                Some(Foreman)
            ));

            // STUCK -> READY (Governor, Planner, and Foreman)
            assert!(TaskMachine::is_transition_legal(
                Stuck,
                Ready,
                Some(Governor)
            ));
            assert!(TaskMachine::is_transition_legal(
                Stuck,
                Ready,
                Some(Planner)
            ));
            assert!(TaskMachine::is_transition_legal(
                Stuck,
                Ready,
                Some(Foreman)
            ));
            assert!(TaskMachine::is_transition_legal(
                Stuck,
                InProgress,
                Some(Foreman)
            ));

            // STUCK -> DEAD-LETTER (Governor only)
            assert!(TaskMachine::is_transition_legal(
                Stuck,
                DeadLetter,
                Some(Governor)
            ));

            // DEAD-LETTER resurrection (Governor and Planner)
            assert!(TaskMachine::is_transition_legal(
                DeadLetter,
                Pending,
                Some(Governor)
            ));
            assert!(TaskMachine::is_transition_legal(
                DeadLetter,
                Proposed,
                Some(Planner)
            ));
            assert!(TaskMachine::is_transition_legal(
                DeadLetter,
                Ready,
                Some(Planner)
            ));
            assert!(TaskMachine::is_transition_legal(
                DeadLetter,
                Ready,
                Some(Foreman)
            ));
            assert!(!TaskMachine::is_transition_legal(
                DeadLetter,
                Ready,
                Some(Smith)
            ));

            // DEAD-LETTER -> DEPRECATED (Governor and Planner)
            assert!(TaskMachine::is_transition_legal(
                DeadLetter,
                Deprecated,
                Some(Governor)
            ));
            assert!(TaskMachine::is_transition_legal(
                DeadLetter,
                Deprecated,
                Some(Planner)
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

            // APPROVED -> COMPLETED (Governor and Integrator)
            assert!(!TaskMachine::is_transition_legal(Approved, Completed, None));
            assert!(TaskMachine::is_transition_legal(
                Approved,
                Completed,
                Some(Governor)
            ));
            assert!(TaskMachine::is_transition_legal(
                Approved,
                Completed,
                Some(Integrator)
            ));
            assert!(!TaskMachine::is_transition_legal(
                Approved,
                Completed,
                Some(Smith)
            ));
        }

        #[test]
        fn should_reject_invalid_task_transitions() {
            use AgentRole::*;
            use TaskStatus::*;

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

            // Test administrative override with None role is denied
            assert!(!TaskMachine::is_transition_legal(Pending, Ready, None));
            assert!(!TaskMachine::is_transition_legal(Ready, InProgress, None));
            assert!(!TaskMachine::is_transition_legal(InProgress, Review, None));
            assert!(!TaskMachine::is_transition_legal(Review, Approved, None));
        }

        #[test]
        fn should_validate_recovery_transitions() {
            use AgentRole::*;
            use TaskStatus::*;

            // PROPOSED -> IN_PROGRESS (Governor only)
            assert!(TaskMachine::is_transition_legal(
                Proposed,
                InProgress,
                Some(Governor)
            ));
            assert!(!TaskMachine::is_transition_legal(
                Proposed,
                InProgress,
                Some(Chief)
            ));

            // STUCK -> IN_PROGRESS (Governor, Planner, and Foreman)
            assert!(TaskMachine::is_transition_legal(
                Stuck,
                InProgress,
                Some(Governor)
            ));
            assert!(TaskMachine::is_transition_legal(
                Stuck,
                InProgress,
                Some(Planner)
            ));
            assert!(TaskMachine::is_transition_legal(
                Stuck,
                InProgress,
                Some(Foreman)
            ));
        }

        #[test]
        fn should_enforce_role_restrictions_on_review_approval() {
            use AgentRole::*;
            use TaskStatus::*;

            // CHIEF and FOREMAN are NO LONGER allowed to transition directly to APPROVED (RE-38)
            assert!(!TaskMachine::is_transition_legal(
                Review,
                Approved,
                Some(Chief)
            ));
            assert!(!TaskMachine::is_transition_legal(
                Review,
                Approved,
                Some(Foreman)
            ));
        }

        #[test]
        fn should_allow_only_authorized_roles_to_mark_tasks_stuck() {
            use AgentRole::*;
            use TaskStatus::*;

            // Governor and Foreman
            assert!(TaskMachine::is_transition_legal(
                Ready,
                Stuck,
                Some(Governor)
            ));
            assert!(!TaskMachine::is_transition_legal(Ready, Stuck, Some(Smith)));
            assert!(TaskMachine::is_transition_legal(
                Ready,
                Stuck,
                Some(Foreman)
            ));
        }
    }

    mod when_transitioning_pulse_phases {
        use super::*;

        #[test]
        fn should_validate_standard_phase_transitions() {
            use AgentRole::*;
            use PulsePhase::*;

            // Initial state and Foreman recovery transitions
            assert!(PulseMachine::is_phase_transition_legal(
                Idle,
                Implementation,
                Some(Foreman)
            ));
            assert!(PulseMachine::is_phase_transition_legal(
                Idle,
                Audit,
                Some(Foreman)
            ));
            assert!(PulseMachine::is_phase_transition_legal(
                Idle,
                AuditPending,
                Some(Foreman)
            ));
            assert!(PulseMachine::is_phase_transition_legal(
                Idle,
                Inspection,
                Some(Foreman)
            ));
            assert!(!PulseMachine::is_phase_transition_legal(
                Idle,
                Implementation,
                Some(Smith)
            ));
            assert!(!PulseMachine::is_phase_transition_legal(
                Idle,
                Audit,
                Some(Auditor)
            ));

            // Smith loop
            assert!(PulseMachine::is_phase_transition_legal(
                Implementation,
                InspectionPending,
                Some(Smith)
            ));
            assert!(!PulseMachine::is_phase_transition_legal(
                Implementation,
                InspectionPending,
                Some(Foreman)
            ));
            assert!(PulseMachine::is_phase_transition_legal(
                InspectionPending,
                Inspection,
                Some(Foreman)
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

            // Recovery/Reset (Governor and Foreman)
            assert!(PulseMachine::is_phase_transition_legal(
                Audit,
                Idle,
                Some(Governor)
            ));
            assert!(PulseMachine::is_phase_transition_legal(
                Audit,
                Idle,
                Some(Foreman)
            ));
            assert!(PulseMachine::is_phase_transition_legal(
                Audit,
                Implementation,
                Some(Governor)
            ));
        }

        #[test]
        fn should_allow_foreman_recovery_from_pending_phases() {
            use AgentRole::*;
            use PulsePhase::*;

            // Allow Foreman to transition from pending phases to ReworkRequired
            assert!(PulseMachine::is_phase_transition_legal(
                InspectionPending,
                ReworkRequired,
                Some(Foreman)
            ));
            assert!(PulseMachine::is_phase_transition_legal(
                AuditPending,
                ReworkRequired,
                Some(Foreman)
            ));
            assert!(PulseMachine::is_phase_transition_legal(
                ReviewPending,
                ReworkRequired,
                Some(Foreman)
            ));

            // Smith/Inspector/etc should NOT be able to do this
            assert!(!PulseMachine::is_phase_transition_legal(
                InspectionPending,
                ReworkRequired,
                Some(Smith)
            ));
            assert!(!PulseMachine::is_phase_transition_legal(
                AuditPending,
                ReworkRequired,
                Some(Inspector)
            ));
        }

        #[test]
        fn should_reject_transitions_with_no_role() {
            use PulsePhase::*;

            // None role is no longer allowed to bypass transitions
            assert!(!PulseMachine::is_phase_transition_legal(
                Audit,
                Implementation,
                None
            ));
            assert!(!PulseMachine::is_phase_transition_legal(Idle, Review, None));
        }
    }
}

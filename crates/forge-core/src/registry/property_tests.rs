use super::manifest::*;
use super::pulse::*;
use super::task::*;
use crate::pure::task_machine::{AgentRole, BlueprintStatus, ProjectPhase, TaskStatus};
use proptest::prelude::*;

// 1. Core Data Structures (Manifest, Blueprints, Tasks)
impl Arbitrary for StackDependency {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*",                              // name
            ".*",                              // cmd
            prop::collection::vec(".*", 0..3), // args
        )
            .prop_map(|(name, cmd, args)| StackDependency { name, cmd, args })
            .boxed()
    }
}

impl Arbitrary for TechnologyStack {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*",                                                  // name
            prop::collection::vec(any::<StackDependency>(), 0..5), // dependencies
        )
            .prop_map(|(name, dependencies)| TechnologyStack { name, dependencies })
            .boxed()
    }
}

impl Arbitrary for GateDefinition {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*",                                                  // command
            prop::option::of(any::<f64>()),                        // threshold
            prop::collection::vec(any::<StackDependency>(), 0..3), // dependencies
        )
            .prop_map(|(command, threshold, dependencies)| GateDefinition {
                command,
                threshold,
                dependencies,
            })
            .boxed()
    }
}

impl Arbitrary for ModularityConfig {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (any::<usize>(),)
            .prop_map(|(max_file_lines,)| ModularityConfig { max_file_lines })
            .boxed()
    }
}

impl Arbitrary for RetentionPolicy {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (any::<u64>(),)
            .prop_map(|(archive_retention_days,)| RetentionPolicy {
                archive_retention_days,
            })
            .boxed()
    }
}

impl Arbitrary for PurityConfig {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            prop::collection::vec(".*", 0..3), // pure_directories
            prop::collection::vec(".*", 0..5), // forbidden_patterns
            prop::collection::vec(".*", 0..3), // extensions
        )
            .prop_map(
                |(pure_directories, forbidden_patterns, extensions)| PurityConfig {
                    pure_directories,
                    forbidden_patterns,
                    extensions,
                },
            )
            .boxed()
    }
}

impl Arbitrary for FacilityConfig {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            prop::collection::btree_map(".*", any::<GateDefinition>(), 0..5), // gates
            any::<ModularityConfig>(),
            any::<TechnologyStack>(),
            prop::option::of(any::<RetentionPolicy>()),
            prop::option::of(any::<PurityConfig>()),
        )
            .prop_map(
                |(gates, modularity, stack, retention, purity)| FacilityConfig {
                    gates,
                    modularity,
                    stack: Some(stack),
                    retention,
                    purity,
                },
            )
            .boxed()
    }
}

impl Arbitrary for SpecificationEntry {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*",                                       // id
            ".*",                                       // title
            ".*",                                       // file
            prop::option::of(".*"),                     // blueprint
            prop::option::of(any::<BlueprintStatus>()), // status
        )
            .prop_map(|(id, title, file, blueprint, status)| SpecificationEntry {
                id,
                title,
                file,
                blueprint,
                status,
            })
            .boxed()
    }
}

impl Arbitrary for Manifest {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*",                                                // project
            ".*",                                                // version
            prop::option::of(prop::collection::vec(".*", 0..5)), // production_schedule
            any::<FacilityConfig>(),
            prop::collection::vec(any::<SpecificationEntry>(), 0..5),
        )
            .prop_map(
                |(project, version, production_schedule, config, specifications)| Manifest {
                    project,
                    version,
                    production_schedule,
                    config,
                    specifications,
                    status: ProjectPhase::default(),
                },
            )
            .boxed()
    }
}

impl Arbitrary for Task {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*", // id
            ".*", // blueprint
            ".*", // title
            any::<TaskStatus>(),
            prop::collection::vec(".*", 0..3), // depends_on
            prop::collection::vec(".*", 0..3), // blocks
            prop::collection::vec(".*", 0..5), // ears_requirements
            prop::collection::vec(any::<Finding>(), 0..3), // findings
        )
            .prop_map(
                |(
                    id,
                    blueprint,
                    title,
                    status,
                    depends_on,
                    blocks,
                    ears_requirements,
                    findings,
                )| {
                    Task {
                        id,
                        blueprint,
                        title,
                        status,
                        depends_on,
                        blocks,
                        ears_requirements,
                        bdd_scenarios: Vec::new(),
                        findings,
                        review: None,
                    }
                },
            )
            .boxed()
    }
}

// 2. Pulse Data (Leases, Checkpoints, Findings)
impl Arbitrary for Lease {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*",         // agent
            any::<u64>(), // expires_at_secs
        )
            .prop_map(|(agent, expires_at_secs)| Lease {
                agent,
                expires_at_secs,
            })
            .boxed()
    }
}

impl Arbitrary for Finding {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*", // agent
            ".*", // verdict
            ".*", // details
        )
            .prop_map(|(agent, verdict, details)| Finding {
                agent,
                verdict,
                details,
                data: None,
                timestamp_secs: 0,
            })
            .boxed()
    }
}

impl Arbitrary for ErrorContext {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*",         // message
            any::<u32>(), // retry_count
        )
            .prop_map(|(message, retry_count)| ErrorContext {
                message,
                retry_count,
                agent: "test".to_string(),
                diagnostic_data: None,
                timestamp_secs: 0,
            })
            .boxed()
    }
}

impl Arbitrary for Checkpoint {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*", // phase
            ".*", // description
        )
            .prop_map(|(phase, description)| Checkpoint {
                timestamp_secs: 0,
                phase,
                description,
                data: None,
            })
            .boxed()
    }
}

impl Arbitrary for Lesson {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*", // agent
            ".*", // insight
            ".*", // category
        )
            .prop_map(|(agent, insight, category)| Lesson {
                agent,
                timestamp_secs: 0,
                insight,
                category,
            })
            .boxed()
    }
}

impl Arbitrary for PulseContext {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            any::<ProjectPhase>(),
            any::<AgentRole>(),
            prop::collection::vec(".*", 0..5), // completed_steps
            prop::collection::vec(".*", 0..5), // planned_steps
            any::<u32>(),                      // failure_count
        )
            .prop_map(
                |(current_phase, assigned_role, completed_steps, planned_steps, failure_count)| {
                    PulseContext {
                        current_phase: current_phase.to_string(),
                        assigned_role: Some(assigned_role),
                        completed_steps,
                        planned_steps,
                        failure_count,
                        last_error: None,
                    }
                },
            )
            .boxed()
    }
}

impl Arbitrary for ReviewPackage {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*", // summary
            ".*", // verdict
        )
            .prop_map(|(summary, verdict)| ReviewPackage {
                summary,
                traceability: std::collections::BTreeMap::new(),
                quality_gates: std::collections::BTreeMap::new(),
                verdict,
            })
            .boxed()
    }
}

impl Arbitrary for TaskPulse {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            prop::option::of(any::<Lease>()),
            prop::option::of(any::<PulseContext>()),
            prop::collection::vec(any::<Checkpoint>(), 0..5),
        )
            .prop_map(|(lease, context, checkpoints)| TaskPulse {
                lease,
                context,
                checkpoints,
                memory: Vec::new(),
                findings: Vec::new(),
                review: None,
            })
            .boxed()
    }
}

impl Arbitrary for crate::registry::Blueprint {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*",                              // id
            ".*",                              // title
            ".*",                              // specification
            any::<BlueprintStatus>(),          // status
            prop::collection::vec(".*", 0..5), // tasks
        )
            .prop_map(
                |(id, title, specification, status, tasks)| crate::registry::Blueprint {
                    id,
                    title,
                    specification,
                    status: Some(status),
                    tasks,
                },
            )
            .boxed()
    }
}

proptest! {
    #[test]
    fn test_manifest_serialization_roundtrip(manifest in any::<Manifest>()) {
        let serialized = serde_json::to_string(&manifest).unwrap();
        let deserialized: Manifest = serde_json::from_str(&serialized).unwrap();
        assert_eq!(manifest, deserialized);
    }

    #[test]
    fn test_task_serialization_roundtrip(task in any::<Task>()) {
        let serialized = serde_json::to_string(&task).unwrap();
        let deserialized: Task = serde_json::from_str(&serialized).unwrap();
        assert_eq!(task, deserialized);
    }

    #[test]
    fn test_task_pulse_serialization_roundtrip(pulse in any::<TaskPulse>()) {
        let serialized = serde_json::to_string(&pulse).unwrap();
        let deserialized: TaskPulse = serde_json::from_str(&serialized).unwrap();
        assert_eq!(pulse, deserialized);
    }

    #[test]
    fn test_error_context_serialization_roundtrip(ctx in any::<ErrorContext>()) {
        let serialized = serde_json::to_string(&ctx).unwrap();
        let deserialized: ErrorContext = serde_json::from_str(&serialized).unwrap();
        assert_eq!(ctx, deserialized);
    }

    #[test]
    fn test_lease_serialization_roundtrip(lease in any::<Lease>()) {
        let serialized = serde_json::to_string(&lease).unwrap();
        let deserialized: Lease = serde_json::from_str(&serialized).unwrap();
        assert_eq!(lease, deserialized);
    }

    #[test]
    fn test_finding_serialization_roundtrip(finding in any::<Finding>()) {
        let serialized = serde_json::to_string(&finding).unwrap();
        let deserialized: Finding = serde_json::from_str(&serialized).unwrap();
        assert_eq!(finding, deserialized);
    }

    #[test]
    fn test_checkpoint_serialization_roundtrip(checkpoint in any::<Checkpoint>()) {
        let serialized = serde_json::to_string(&checkpoint).unwrap();
        let deserialized: Checkpoint = serde_json::from_str(&serialized).unwrap();
        assert_eq!(checkpoint, deserialized);
    }

    #[test]
    fn test_lesson_serialization_roundtrip(lesson in any::<Lesson>()) {
        let serialized = serde_json::to_string(&lesson).unwrap();
        let deserialized: Lesson = serde_json::from_str(&serialized).unwrap();
        assert_eq!(lesson, deserialized);
    }

    #[test]
    fn test_blueprint_serialization_roundtrip(blueprint in any::<crate::registry::Blueprint>()) {
        let serialized = serde_json::to_string(&blueprint).unwrap();
        let mut deserialized: crate::registry::Blueprint = serde_json::from_str(&serialized).unwrap();
        // tasks is skip_serializing, so it won't roundtrip.
        deserialized.tasks = blueprint.tasks.clone();
        assert_eq!(blueprint, deserialized);
    }

    #[test]
    fn test_review_package_serialization_roundtrip(package in any::<ReviewPackage>()) {
        let serialized = serde_json::to_string(&package).unwrap();
        let deserialized: ReviewPackage = serde_json::from_str(&serialized).unwrap();
        assert_eq!(package, deserialized);
    }

    #[test]
    fn test_pulse_context_serialization_roundtrip(context in any::<PulseContext>()) {
        let serialized = serde_json::to_string(&context).unwrap();
        let deserialized: PulseContext = serde_json::from_str(&serialized).unwrap();
        assert_eq!(context, deserialized);
    }
}

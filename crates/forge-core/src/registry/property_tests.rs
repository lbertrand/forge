use crate::pure::task_machine::{AgentRole, BlueprintStatus, ProjectPhase, TaskStatus};
use crate::registry::*;
use proptest::prelude::*;

// Helper for generating random JSON values (excluding arbitrary floats for precision stability)
fn any_json() -> impl Strategy<Value = serde_json::Value> {
    prop_oneof![
        any::<bool>().prop_map(serde_json::Value::Bool),
        any::<i64>().prop_map(|i| serde_json::Value::Number(serde_json::Number::from(i))),
        ".*".prop_map(serde_json::Value::String),
    ]
}

impl Arbitrary for Task {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            (
                ".*", // id
                ".*", // blueprint
                ".*", // title
                any::<TaskStatus>(),
            ),
            (
                prop::collection::vec(".*", 0..5),  // depends_on
                prop::collection::vec(".*", 0..5),  // blocks
                prop::collection::vec(".*", 0..10), // ears_requirements
                prop::collection::vec(".*", 0..5),  // bdd_scenarios
            ),
            (
                prop::collection::vec(any::<Finding>(), 0..5),
                prop::option::of(any::<ReviewPackage>()),
            ),
        )
            .prop_map(
                |(
                    (id, blueprint, title, status),
                    (depends_on, blocks, ears_requirements, bdd_scenarios),
                    (findings, review),
                )| {
                    Task {
                        id,
                        blueprint,
                        title,
                        status,
                        depends_on,
                        blocks,
                        ears_requirements,
                        bdd_scenarios,
                        findings,
                        review,
                    }
                },
            )
            .boxed()
    }
}

impl Arbitrary for Lease {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (".*", any::<u64>())
            .prop_map(|(agent, expires_at_secs)| Lease {
                agent,
                expires_at_secs,
            })
            .boxed()
    }
}

impl Arbitrary for ReviewPackage {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*",                                          // summary
            prop::collection::btree_map(".*", ".*", 0..5), // traceability
            prop::collection::btree_map(".*", ".*", 0..5), // quality_gates
            ".*",                                          // verdict
        )
            .prop_map(
                |(summary, traceability, quality_gates, verdict)| ReviewPackage {
                    summary,
                    traceability,
                    quality_gates,
                    verdict,
                },
            )
            .boxed()
    }
}

impl Arbitrary for PulseContext {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*", // current_phase
            prop::option::of(any::<AgentRole>()),
            prop::collection::vec(".*", 0..10), // completed_steps
            prop::option::of(any::<ErrorContext>()),
            prop::collection::vec(".*", 0..10), // planned_steps
            0..10u32,                           // failure_count
        )
            .prop_map(
                |(
                    current_phase,
                    assigned_role,
                    completed_steps,
                    last_error,
                    planned_steps,
                    failure_count,
                )| {
                    PulseContext {
                        current_phase,
                        assigned_role,
                        completed_steps,
                        last_error,
                        planned_steps,
                        failure_count,
                    }
                },
            )
            .boxed()
    }
}

impl Arbitrary for ErrorContext {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*",          // agent
            0..1000000u64, // timestamp_secs
            ".*",          // message
            0..5u32,       // retry_count
            prop::option::of(any_json()),
        )
            .prop_map(
                |(agent, timestamp_secs, message, retry_count, diagnostic_data)| ErrorContext {
                    agent,
                    timestamp_secs,
                    message,
                    retry_count,
                    diagnostic_data,
                },
            )
            .boxed()
    }
}

impl Arbitrary for Finding {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*",          // agent
            0..1000000u64, // timestamp_secs
            ".*",          // verdict
            ".*",          // details
            prop::option::of(any_json()),
        )
            .prop_map(|(agent, timestamp_secs, verdict, details, data)| Finding {
                agent,
                timestamp_secs,
                verdict,
                details,
                data,
            })
            .boxed()
    }
}

impl Arbitrary for Lesson {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*",          // agent
            0..1000000u64, // timestamp_secs
            ".*",          // insight
            ".*",          // category
        )
            .prop_map(|(agent, timestamp_secs, insight, category)| Lesson {
                agent,
                timestamp_secs,
                insight,
                category,
            })
            .boxed()
    }
}

impl Arbitrary for Checkpoint {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            0..1000000u64, // timestamp_secs
            ".*",          // phase
            ".*",          // description
            prop::option::of(any_json()),
        )
            .prop_map(|(timestamp_secs, phase, description, data)| Checkpoint {
                timestamp_secs,
                phase,
                description,
                data,
            })
            .boxed()
    }
}

impl Arbitrary for Blueprint {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*", // id
            ".*", // title
            ".*", // specification
            prop::option::of(any::<BlueprintStatus>()),
            prop::collection::vec(".*", 0..10), // tasks
        )
            .prop_map(|(id, title, specification, status, tasks)| Blueprint {
                id,
                title,
                specification,
                status,
                tasks,
            })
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
            ".*", // project
            ".*", // version
            any::<FacilityConfig>(),
            prop::collection::vec(any::<SpecificationEntry>(), 0..5),
        )
            .prop_map(|(project, version, config, specifications)| Manifest {
                project,
                version,
                production_schedule: None,
                config,
                specifications,
                status: ProjectPhase::default(),
            })
            .boxed()
    }
}

impl Arbitrary for GateDefinition {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*",                                                  // command
            prop::collection::vec(any::<StackDependency>(), 0..3), // dependencies
        )
            .prop_map(|(command, dependencies)| GateDefinition {
                command,
                dependencies,
            })
            .boxed()
    }
}

impl Arbitrary for FacilityConfig {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            prop::collection::btree_map(".*", any::<GateDefinition>(), 0..5), // gates
            any::<TechnologyStack>(),
            prop::option::of(any::<RetentionPolicy>()),
            prop::option::of(any::<PurityConfig>()),
        )
            .prop_map(|(gates, stack, retention, purity)| FacilityConfig {
                gates,
                stack: Some(stack),
                retention,
                purity,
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

impl Arbitrary for TechnologyStack {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*", // name
            prop::collection::vec(any::<StackDependency>(), 0..5),
        )
            .prop_map(|(name, dependencies)| TechnologyStack { name, dependencies })
            .boxed()
    }
}

impl Arbitrary for StackDependency {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            ".*",                              // name
            ".*",                              // cmd
            prop::collection::vec(".*", 0..5), // args
        )
            .prop_map(|(name, cmd, args)| StackDependency { name, cmd, args })
            .boxed()
    }
}

impl Arbitrary for RetentionPolicy {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (0..365u64)
            .prop_map(|archive_retention_days| RetentionPolicy {
                archive_retention_days,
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
            prop::collection::vec(any::<Lesson>(), 0..5),
        )
            .prop_map(|(lease, context, checkpoints, memory)| TaskPulse {
                lease,
                context,
                checkpoints,
                memory,
                findings: Vec::new(),
                review: None,
            })
            .boxed()
    }
}

proptest! {
    #[test]
    fn test_task_serialization_roundtrip(task in any::<Task>()) {
        let serialized = serde_json::to_string(&task).unwrap();
        let deserialized: Task = serde_json::from_str(&serialized).unwrap();
        assert_eq!(task, deserialized);
    }

    #[test]
    fn test_blueprint_serialization_roundtrip(blueprint in any::<Blueprint>()) {
        let serialized = serde_json::to_string(&blueprint).unwrap();
        let deserialized: Blueprint = serde_json::from_str(&serialized).unwrap();
        let mut expected = blueprint.clone();
        expected.tasks = vec![];
        assert_eq!(expected, deserialized);
    }

    #[test]
    fn test_manifest_serialization_roundtrip(manifest in any::<Manifest>()) {
        let serialized = serde_json::to_string(&manifest).unwrap();
        let deserialized: Manifest = serde_json::from_str(&serialized).unwrap();
        assert_eq!(manifest, deserialized);
    }

    #[test]
    fn test_lease_serialization_roundtrip(lease in any::<Lease>()) {
        let serialized = serde_json::to_string(&lease).unwrap();
        let deserialized: Lease = serde_json::from_str(&serialized).unwrap();
        assert_eq!(lease, deserialized);
    }

    #[test]
    fn test_task_pulse_serialization_roundtrip(pulse in any::<TaskPulse>()) {
        let serialized = serde_json::to_string(&pulse).unwrap();
        let deserialized: TaskPulse = serde_json::from_str(&serialized).unwrap();
        assert_eq!(pulse, deserialized);
    }

    #[test]
    fn test_pulse_context_serialization_roundtrip(ctx in any::<PulseContext>()) {
        let serialized = serde_json::to_string(&ctx).unwrap();
        let deserialized: PulseContext = serde_json::from_str(&serialized).unwrap();
        assert_eq!(ctx, deserialized);
    }

    #[test]
    fn test_finding_serialization_roundtrip(finding in any::<Finding>()) {
        let serialized = serde_json::to_string(&finding).unwrap();
        let deserialized: Finding = serde_json::from_str(&serialized).unwrap();
        assert_eq!(finding, deserialized);
    }

    #[test]
    fn test_lesson_serialization_roundtrip(lesson in any::<Lesson>()) {
        let serialized = serde_json::to_string(&lesson).unwrap();
        let deserialized: Lesson = serde_json::from_str(&serialized).unwrap();
        assert_eq!(lesson, deserialized);
    }

    #[test]
    fn test_checkpoint_serialization_roundtrip(cp in any::<Checkpoint>()) {
        let serialized = serde_json::to_string(&cp).unwrap();
        let deserialized: Checkpoint = serde_json::from_str(&serialized).unwrap();
        assert_eq!(cp, deserialized);
    }

    #[test]
    fn test_error_context_serialization_roundtrip(err in any::<ErrorContext>()) {
        let serialized = serde_json::to_string(&err).unwrap();
        let deserialized: ErrorContext = serde_json::from_str(&serialized).unwrap();
        assert_eq!(err, deserialized);
    }

    #[test]
    fn test_review_package_serialization_roundtrip(pkg in any::<ReviewPackage>()) {
        let serialized = serde_json::to_string(&pkg).unwrap();
        let deserialized: ReviewPackage = serde_json::from_str(&serialized).unwrap();
        assert_eq!(pkg, deserialized);
    }
}

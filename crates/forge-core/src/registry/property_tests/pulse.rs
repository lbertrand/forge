use super::*;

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

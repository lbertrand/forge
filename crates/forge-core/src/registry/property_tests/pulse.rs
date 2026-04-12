use super::*;

// 2. Pulse Data (Leases, Checkpoints, Findings)
impl Arbitrary for Lease {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            "[a-zA-Z0-9_-]*",    // agent
            0..=i64::MAX as u64, // expires_at_secs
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
            "[a-zA-Z0-9_-]*",          // agent
            "[a-zA-Z0-9 _.,?!#()+-]*", // verdict
            "[a-zA-Z0-9 _.,?!#()+-]*", // details
            0..=i64::MAX as u64,       // timestamp_secs
        )
            .prop_map(|(agent, verdict, details, timestamp_secs)| Finding {
                agent,
                verdict,
                details,
                data: None,
                timestamp_secs,
            })
            .boxed()
    }
}

impl Arbitrary for ErrorContext {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            "[a-zA-Z0-9 _.,?!#()+-]*", // message
            any::<u32>(),              // retry_count
            0..=i64::MAX as u64,       // timestamp_secs
        )
            .prop_map(|(message, retry_count, timestamp_secs)| ErrorContext {
                message,
                retry_count,
                agent: "test".to_string(),
                diagnostic_data: None,
                timestamp_secs,
            })
            .boxed()
    }
}

impl Arbitrary for Checkpoint {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            "[a-zA-Z0-9_-]*",          // phase
            "[a-zA-Z0-9 _.,?!#()+-]*", // description
            0..=i64::MAX as u64,       // timestamp_secs
        )
            .prop_map(|(phase, description, timestamp_secs)| Checkpoint {
                timestamp_secs,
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
            "[a-zA-Z0-9_-]*",          // agent
            "[a-zA-Z0-9 _.,?!#()+-]*", // insight
            "[a-zA-Z0-9_-]*",          // category
            0..=i64::MAX as u64,       // timestamp_secs
        )
            .prop_map(|(agent, insight, category, timestamp_secs)| Lesson {
                agent,
                timestamp_secs,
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
            any::<TaskStatus>(),
            any::<ProjectPhase>(),
            any::<AgentRole>(),
            prop::collection::vec("[a-zA-Z0-9 _.,?!#()+-]*", 0..5), // completed_steps
            prop::collection::vec("[a-zA-Z0-9 _.,?!#()+-]*", 0..5), // planned_steps
            any::<u32>(),                                           // failure_count
            any::<u32>(),                                           // rework_count
        )
            .prop_map(
                |(
                    status,
                    current_phase,
                    assigned_role,
                    completed_steps,
                    planned_steps,
                    failure_count,
                    rework_count,
                )| {
                    PulseContext {
                        status: Some(status),
                        current_phase: current_phase.to_string(),
                        assigned_role: Some(assigned_role),
                        completed_steps,
                        planned_steps,
                        failure_count,
                        rework_count,
                        last_error: None,
                        ..Default::default()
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
            "[a-zA-Z0-9 _.,?!#()+-]*", // summary
            "[a-zA-Z0-9 _.,?!#()+-]*", // verdict
        )
            .prop_map(|(summary, verdict)| ReviewPackage {
                summary,
                traceability: std::collections::BTreeMap::new(),
                quality_gates: std::collections::BTreeMap::new(),
                verdict,
                ..Default::default()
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
                ..Default::default()
            })
            .boxed()
    }
}

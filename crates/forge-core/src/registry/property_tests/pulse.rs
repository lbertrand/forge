use super::*;

// 2. Pulse Data (Leases, ErrorContext)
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
                ..Default::default()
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
                ..Default::default()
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
            any::<u32>(), // failure_count
            any::<u32>(), // rework_count
        )
            .prop_map(
                |(
                    status,
                    current_phase,
                    assigned_role,
                    failure_count,
                    rework_count,
                )| {
                    let mut extra = std::collections::BTreeMap::new();
                    extra.insert("status".to_string(), serde_json::to_value(status).unwrap());
                    PulseContext {
                        current_phase: current_phase.to_string(),
                        assigned_role: Some(assigned_role),
                        failure_count,
                        rework_count,
                        extra,
                    }
                },
            )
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
        )
            .prop_map(|(lease, context)| {
                let mut extra = std::collections::BTreeMap::new();
                if let Some(lease) = lease {
                    extra.insert("lease".to_string(), serde_json::to_value(lease).unwrap());
                }
                TaskPulse {
                    context,
                    extra,
                }
            })
            .boxed()
    }
}

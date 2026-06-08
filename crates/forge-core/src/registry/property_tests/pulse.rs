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
            any::<PulsePhase>(),
            any::<u32>(),
            any::<u32>(),
        )
            .prop_map(
                |(status, phase, failure_count, rework_count)| PulseContext {
                    phase,
                    status: Some(status),
                    failure_count,
                    rework_count,
                    implementation_start_ts: None,
                    extra: Default::default(),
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
                    schema_version: 0,
                    context,
                    extra,
                }
            })
            .boxed()
    }
}

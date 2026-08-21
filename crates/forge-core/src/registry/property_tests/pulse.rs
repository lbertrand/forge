use super::*;
use tempfile::tempdir;

// 2. Pulse Data (Leases, ErrorContext)
impl Arbitrary for Lease {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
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
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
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
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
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
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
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

use proptest::prelude::ProptestConfig;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(20))]
    #[test]
    fn prop_pulse_forward_compatibility(
        pulse in any::<TaskPulse>(),
        extra_key in "[a-zA-Z0-9_-]{3,20}",
        extra_value in "[a-zA-Z0-9_-]{3,20}",
    ) {
        let temp = tempdir().unwrap();
        let project_root = temp.path();
        let global_id = "S0001-B001-T01";

        let mut pulse = pulse;
        pulse.schema_version = crate::pure::migration::CURRENT_SCHEMA_VERSION;

        let unique_extra_key = format!("extra_{extra_key}");
        let val = serde_json::Value::String(extra_value.clone());

        let mut pulse_json = serde_json::to_value(&pulse).unwrap();
        if let Some(obj) = pulse_json.as_object_mut() {
            obj.insert(unique_extra_key.clone(), val.clone());

            if let Some(ctx) = obj.get_mut("context").and_then(|c| c.as_object_mut()) {
                ctx.insert(unique_extra_key.clone(), val.clone());
            }
        }

        let pulse_dir = project_root.join("forge/_runtime/tasks").join(global_id);
        std::fs::create_dir_all(&pulse_dir).unwrap();
        let json_path = pulse_dir.join("pulse.json");
        let json_str = serde_json::to_string(&pulse_json).unwrap();
        std::fs::write(&json_path, json_str).unwrap();

        let deserialized_res = TaskPulse::read(project_root, global_id);
        assert!(deserialized_res.is_ok(), "Deserialization failed: {:?}", deserialized_res.err());
        let deserialized = deserialized_res.unwrap();

        assert_eq!(deserialized.schema_version, pulse.schema_version);
        assert_eq!(deserialized.extra.get(&unique_extra_key), Some(&val));

        if let Some(ctx) = &pulse.context {
            let deserialized_ctx = deserialized.context.as_ref().unwrap();
            assert_eq!(deserialized_ctx.phase, ctx.phase);
            assert_eq!(deserialized_ctx.status, ctx.status);
            assert_eq!(deserialized_ctx.extra.get(&unique_extra_key), Some(&val));
        }
    }
}

use super::*;
use crate::registry::crisis::*;
use tempfile::tempdir;

impl Arbitrary for DependencyAnalysis {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
        (
            prop::collection::vec("[a-zA-Z0-9_-]*", 0..5), // depends_on
            prop::collection::vec("[a-zA-Z0-9_-]*", 0..5), // blocks
        )
            .prop_map(|(depends_on, blocks)| DependencyAnalysis {
                depends_on,
                blocks,
                extra: Default::default(),
            })
            .boxed()
    }
}

impl Arbitrary for ImplementationState {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
        (
            prop::collection::vec("[a-zA-Z0-9_-]*", 0..5), // untracked_modified_files
            prop::option::of("[a-zA-Z0-9 _.,?!#()+-]*"),   // last_diff
        )
            .prop_map(
                |(untracked_modified_files, last_diff)| ImplementationState {
                    untracked_modified_files,
                    last_diff,
                    extra: Default::default(),
                },
            )
            .boxed()
    }
}

impl Arbitrary for VerificationCheck {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
        (
            any::<bool>(), // logic_consistent
            any::<bool>(), // ears_satisfiable
            any::<bool>(), // infrastructure_blockers
        )
            .prop_map(
                |(logic_consistent, ears_satisfiable, infrastructure_blockers)| VerificationCheck {
                    logic_consistent,
                    ears_satisfiable,
                    infrastructure_blockers,
                    extra: Default::default(),
                },
            )
            .boxed()
    }
}

impl Arbitrary for Crisis {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
        (
            "[a-zA-Z0-9_-]*",                                   // global_id
            any::<TaskStatus>(),                                // status
            any::<u32>(),                                       // failure_count
            "[a-zA-Z0-9 _.,?!#()+-]*",                          // title
            any::<DependencyAnalysis>(),                        // dependency_analysis
            prop::collection::vec(any::<ErrorContext>(), 0..3), // error_history
            prop::option::of(any::<ImplementationState>()),     // implementation_state
            prop::option::of(any::<VerificationCheck>()),       // verification_check
        )
            .prop_map(
                |(
                    gid,
                    status,
                    failure_count,
                    title,
                    dependency_analysis,
                    error_history,
                    implementation_state,
                    verification_check,
                )| {
                    Crisis {
                        schema_version: 0,
                        gid,
                        status,
                        failure_count,
                        title,
                        dependency_analysis,
                        error_history,
                        implementation_state,
                        verification_check,
                        extra: Default::default(),
                    }
                },
            )
            .boxed()
    }
}

use proptest::prelude::ProptestConfig;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(20))]
    #[test]
    fn prop_patch_crisis_integrity(crisis in any::<Crisis>(), new_title in "[a-zA-Z0-9 _.,?!#()+-]*") {
        let temp = tempdir().unwrap();
        let project_root = temp.path();

        // Setup initial crisis
        write_crisis(project_root, &crisis).unwrap();

        let patch = serde_json::json!({"title": new_title});

        patch_crisis(project_root, &crisis.gid, patch).unwrap();

        let updated = read_crisis(project_root, &crisis.gid).unwrap();
        assert_eq!(updated.title, new_title);
        // Status should be preserved
        assert_eq!(updated.status, crisis.status);
    }

    #[test]
    fn prop_crisis_forward_compatibility(
        crisis in any::<Crisis>(),
        extra_key in "[a-zA-Z0-9_-]{3,20}",
        extra_value in "[a-zA-Z0-9_-]{3,20}",
    ) {
        let temp = tempdir().unwrap();
        let project_root = temp.path();

        let mut crisis = crisis;
        crisis.schema_version = crate::pure::migration::CURRENT_SCHEMA_VERSION;

        let unique_extra_key = format!("extra_{extra_key}");
        let val = serde_json::Value::String(extra_value.clone());

        let mut crisis_json = serde_json::to_value(&crisis).unwrap();
        if let Some(obj) = crisis_json.as_object_mut() {
            obj.insert(unique_extra_key.clone(), val.clone());

            if let Some(dep) = obj.get_mut("dependency_analysis").and_then(|d| d.as_object_mut()) {
                dep.insert(unique_extra_key.clone(), val.clone());
            }
            if let Some(impl_state) = obj.get_mut("implementation_state").and_then(|i| i.as_object_mut()) {
                impl_state.insert(unique_extra_key.clone(), val.clone());
            }
            if let Some(verify) = obj.get_mut("verification_check").and_then(|v| v.as_object_mut()) {
                verify.insert(unique_extra_key.clone(), val.clone());
            }
        }

        let task_dir = project_root.join("forge/_runtime/tasks").join(&crisis.gid);
        std::fs::create_dir_all(&task_dir).unwrap();
        let json_path = task_dir.join("crisis.json");
        let json_str = serde_json::to_string(&crisis_json).unwrap();
        std::fs::write(&json_path, json_str).unwrap();

        let deserialized_res = read_crisis(project_root, &crisis.gid);
        assert!(deserialized_res.is_ok(), "Deserialization failed: {:?}", deserialized_res.err());
        let deserialized = deserialized_res.unwrap();

        assert_eq!(deserialized.gid, crisis.gid);
        assert_eq!(deserialized.status, crisis.status);
        assert_eq!(deserialized.extra.get(&unique_extra_key), Some(&val));

        assert_eq!(deserialized.dependency_analysis.depends_on, crisis.dependency_analysis.depends_on);
        assert_eq!(deserialized.dependency_analysis.extra.get(&unique_extra_key), Some(&val));

        if let Some(impl_state) = &crisis.implementation_state {
            let deserialized_impl = deserialized.implementation_state.as_ref().unwrap();
            assert_eq!(deserialized_impl.untracked_modified_files, impl_state.untracked_modified_files);
            assert_eq!(deserialized_impl.extra.get(&unique_extra_key), Some(&val));
        }
        if let Some(verify) = &crisis.verification_check {
            let deserialized_verify = deserialized.verification_check.as_ref().unwrap();
            assert_eq!(deserialized_verify.logic_consistent, verify.logic_consistent);
            assert_eq!(deserialized_verify.extra.get(&unique_extra_key), Some(&val));
        }
    }
}

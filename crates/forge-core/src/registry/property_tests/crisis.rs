use super::*;
use crate::registry::crisis::*;
use tempfile::tempdir;

impl Arbitrary for DependencyAnalysis {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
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
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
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
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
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
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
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

proptest! {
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
}

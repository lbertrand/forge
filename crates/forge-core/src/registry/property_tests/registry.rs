use super::*;

// 1. Core Data Structures (Manifest, Blueprints, Tasks)
impl Arbitrary for StackDependency {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            "[a-zA-Z0-9_-]*",                              // name
            "[a-zA-Z0-9_-]*",                              // cmd
            prop::collection::vec("[a-zA-Z0-9_-]*", 0..3), // args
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
            "[a-zA-Z0-9_-]*",                                      // name
            prop::collection::vec(any::<StackDependency>(), 0..5), // dependencies
        )
            .prop_map(|(name, dependencies)| TechnologyStack { name, dependencies })
            .boxed()
    }
}
impl Arbitrary for GateDefinition {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;

    fn arbitrary_with(_args: Self::Parameters) -> Self::Strategy {
        (
            "[a-zA-Z0-9_-]*",
            prop::option::of(0.0..1000.0f64),
            prop::option::of("[a-zA-Z0-9_-]*"),
            prop::collection::vec(any::<StackDependency>(), 0..3),
        )
            .prop_map(
                |(command, threshold, summary_line_pattern, dependencies)| GateDefinition {
                    command,
                    threshold,
                    summary_line_pattern,
                    dependencies,
                },
            )
            .boxed()
    }
}

impl Arbitrary for ModularityConfig {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (0..=i64::MAX as usize,)
            .prop_map(|(max_file_lines,)| ModularityConfig { max_file_lines })
            .boxed()
    }
}

impl Arbitrary for RetentionPolicy {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (0..=i64::MAX as u64,)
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
            prop::collection::vec("[a-zA-Z0-9_-]*", 0..3), // pure_directories
            prop::collection::vec("[a-zA-Z0-9_-]*", 0..5), // forbidden_patterns
            prop::collection::vec("[a-zA-Z0-9_-]*", 0..3), // extensions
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
            prop::collection::btree_map("[a-zA-Z0-9_-]*", any::<GateDefinition>(), 0..5), // gates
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
            "[a-zA-Z0-9_-]*",                           // id
            "[a-zA-Z0-9 _-]*",                          // title (allow spaces)
            "[a-zA-Z0-9._/-]*",                         // file
            prop::option::of("[a-zA-Z0-9_-]*"),         // blueprint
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
            "[a-zA-Z0-9 _-]*",                                                // project
            "[a-zA-Z0-9._-]*",                                                // version
            prop::option::of(prop::collection::vec("[a-zA-Z0-9 _-]*", 0..5)), // production_schedule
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
            "[a-zA-Z0-9_-]*",  // id
            "[a-zA-Z0-9_-]*",  // blueprint
            "[a-zA-Z0-9 _-]*", // title
            any::<TaskStatus>(),
            prop::collection::vec("[a-zA-Z0-9_-]*", 0..3), // depends_on
            prop::collection::vec("[a-zA-Z0-9_-]*", 0..3), // blocks
            prop::collection::vec("[a-zA-Z0-9 _#-]*", 0..5), // ears_requirements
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

impl Arbitrary for crate::registry::Blueprint {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            "[a-zA-Z0-9_-]*",                              // id
            "[a-zA-Z0-9 _-]*",                             // title
            "[a-zA-Z0-9._/-]*",                            // specification
            any::<BlueprintStatus>(),                      // status
            prop::collection::vec("[a-zA-Z0-9_-]*", 0..5), // tasks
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

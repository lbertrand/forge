use super::*;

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

    fn arbitrary_with(_args: Self::Parameters) -> Self::Strategy {
        (
            ".*",
            prop::option::of(any::<f64>()),
            prop::option::of(".*"),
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

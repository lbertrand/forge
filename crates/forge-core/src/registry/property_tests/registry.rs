use super::*;
use crate::pure::task_machine::VisionStatus;
use tempfile::tempdir;

impl Arbitrary for TaskEntry {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            "[a-zA-Z0-9_-]*",     // id
            "[a-zA-Z0-9 _-]*",    // title
            any::<TaskStatus>(),  // status
            any::<Vec<String>>(), // depends_on
            any::<Vec<String>>(), // blocks
            any::<TaskStatus>(),  // computed_status
            any::<PulsePhase>(),  // computed_phase
        )
            .prop_map(
                |(id, title, status, depends_on, blocks, computed_status, computed_phase)| {
                    TaskEntry {
                        id,
                        title,
                        status,
                        depends_on,
                        blocks,
                        computed_status,
                        computed_phase,
                    }
                },
            )
            .boxed()
    }
}

impl Arbitrary for BlueprintEntry {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (
            "[a-zA-Z0-9_-]*",                                // id
            "[a-zA-Z0-9 _-]*",                               // title
            prop::collection::vec(any::<TaskEntry>(), 0..3), // tasks
        )
            .prop_map(|(id, title, tasks)| BlueprintEntry {
                id,
                title,
                tasks,
                ..Default::default()
            })
            .boxed()
    }
}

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
            "[a-zA-Z0-9_-]*",                                     // id
            "[a-zA-Z0-9 _-]*",                                    // title (allow spaces)
            prop::collection::vec(any::<BlueprintEntry>(), 0..3), // blueprints
        )
            .prop_map(|(id, title, blueprints)| SpecificationEntry {
                id,
                title,
                blueprints,
                ..Default::default()
            })
            .boxed()
    }
}

impl Arbitrary for VisionEntry {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
        (any::<VisionStatus>(),)
            .prop_map(|(status,)| VisionEntry { status })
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
            any::<VisionEntry>(),                                             // vision
            prop::option::of(prop::collection::vec("[a-zA-Z0-9 _-]*", 0..5)), // production_schedule
            any::<FacilityConfig>(),
            prop::collection::vec(any::<SpecificationEntry>(), 0..5),
        )
            .prop_map(
                |(project, version, vision, production_schedule, config, specifications)| {
                    Manifest {
                        project,
                        version,
                        vision,
                        production_schedule,
                        config,
                        specifications,
                    }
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
            "[a-zA-Z0-9_-]*",  // specification
            "[a-zA-Z0-9 _-]*", // title
            any::<TaskStatus>(),
            prop::collection::vec("[a-zA-Z0-9_-]*", 0..3), // depends_on
            prop::collection::vec("[a-zA-Z0-9_-]*", 0..3), // blocks
            prop::collection::vec("[a-zA-Z0-9 _#-]*", 0..5), // ears_requirements
        )
            .prop_map(
                |(
                    id,
                    blueprint,
                    specification,
                    title,
                    status,
                    depends_on,
                    blocks,
                    ears_requirements,
                )| {
                    let mut task = Task {
                        id,
                        blueprint,
                        specification,
                        title,
                        description: None,
                        depends_on,
                        blocks,
                        ears_requirements,
                        bdd_scenarios: Vec::new(),
                        ..Default::default()
                    };
                    task.status = status;
                    task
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
            prop::collection::vec("[a-zA-Z0-9_-]*", 0..5), // tasks
        )
            .prop_map(|(id, title, tasks)| crate::registry::Blueprint { id, title, tasks })
            .boxed()
    }
}

proptest! {
    #[test]
    fn prop_patch_task_integrity(mut task in any::<Task>(), new_title in "[a-zA-Z0-9 _-]*") {
        if task.id.is_empty() {
            task.id = "T01".to_string();
        }
        if task.title.is_empty() {
            task.title = "Test Task".to_string();
        }
        let temp = tempdir().unwrap();
        let task_path = temp.path().join("task.md");

        // Clear dependencies and blocks to avoid DANGLING_REFERENCE/SELF_REFERENCE validation (T03)
        task.depends_on.clear();
        task.blocks.clear();

        write_task(&task_path, &task, None).unwrap();

        let patch = serde_json::json!({"title": new_title});

        patch_task(&task_path, patch, None).unwrap();

        let updated = read_task(&task_path).unwrap();
        assert_eq!(updated.title, new_title.trim());
        assert_eq!(updated.id, task.id);
    }

    #[test]
    fn prop_patch_manifest_integrity(manifest in any::<Manifest>(), max_lines in 1..1000usize) {
        let temp = tempdir().unwrap();
        let manifest_path = temp.path().join("manifest.json");

        write_manifest(&manifest_path, &manifest).unwrap();

        let patch = serde_json::json!({"config": {"modularity": {"max_file_lines": max_lines}}});

        patch_manifest(&manifest_path, patch).unwrap();

        let updated = read_manifest(&manifest_path).unwrap();
        assert_eq!(updated.config.modularity.max_file_lines, max_lines);
        assert_eq!(updated.project, manifest.project);
    }
}

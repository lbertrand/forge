use super::*;
use crate::pure::task_machine::VisionStatus;
use tempfile::tempdir;

impl Arbitrary for TaskEntry {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
        (
            "[a-zA-Z0-9_-]+",     // id (non-empty)
            "[a-zA-Z0-9 _-]+",    // title (non-empty)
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
                        ..Default::default()
                    }
                },
            )
            .boxed()
    }
}

impl Arbitrary for BlueprintEntry {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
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
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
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
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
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
                    ..Default::default()
                },
            )
            .boxed()
    }
}

impl Arbitrary for ModularityConfig {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
        (0..=i64::MAX as usize, 0..=i64::MAX as usize)
            .prop_map(|(max_file_lines, max_test_file_lines)| ModularityConfig {
                max_file_lines,
                max_test_file_lines,
                ..Default::default()
            })
            .boxed()
    }
}

impl Arbitrary for RetentionPolicy {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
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
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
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
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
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
                    ..Default::default()
                },
            )
            .boxed()
    }
}

impl Arbitrary for SpecificationEntry {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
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
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
        (any::<VisionStatus>(),)
            .prop_map(|(status,)| VisionEntry { status })
            .boxed()
    }
}

impl Arbitrary for Manifest {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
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
                        schema_version: 0,
                        vision,
                        production_schedule,
                        config,
                        specifications,
                        ..Default::default()
                    }
                },
            )
            .boxed()
    }
}

impl Arbitrary for Task {
    type Parameters = ();
    type Strategy = BoxedStrategy<Self>;
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
        (
            "[a-zA-Z0-9_-]+",  // id (non-empty)
            "[a-zA-Z0-9_-]*",  // blueprint
            "[a-zA-Z0-9_-]*",  // specification
            "[a-zA-Z0-9 _-]+", // title (non-empty)
            any::<TaskStatus>(),
            prop::collection::vec("[a-zA-Z0-9_-]*", 0..=0), // depends_on (empty to avoid DANGLING_REFERENCE)
            prop::collection::vec("[a-zA-Z0-9_-]*", 0..=0), // blocks (empty to avoid DANGLING_REFERENCE)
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
    fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
        (
            "[a-zA-Z0-9_-]*",                              // id
            "[a-zA-Z0-9 _-]*",                             // title
            prop::collection::vec("[a-zA-Z0-9_-]*", 0..5), // tasks
        )
            .prop_map(|(id, title, tasks)| crate::registry::Blueprint { id, title, tasks })
            .boxed()
    }
}

use proptest::prelude::ProptestConfig;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(20))]
    #[test]
    fn prop_patch_manifest_integrity(manifest in any::<Manifest>(), max_lines in 1..1000usize) {
        let temp = tempdir().unwrap();
        let manifest_path = temp.path().join("manifest.json");

        write_manifest(&manifest_path, &manifest).unwrap();

        let patch = serde_json::json!({"config": {"modularity": {"max_file_lines": max_lines}}});

        patch_manifest(&manifest_path, patch, None).unwrap();
                let updated = read_manifest(&manifest_path, None).unwrap();
        assert_eq!(updated.config.modularity.max_file_lines, max_lines);
        assert_eq!(updated.project, manifest.project);
    }

    #[test]
    fn prop_manifest_forward_compatibility(
        mut manifest in any::<Manifest>(),
        extra_key in "[a-zA-Z0-9_-]{3,20}",
        extra_value in "[a-zA-Z0-9_-]{3,20}",
    ) {
        // Clear fields that are #[serde(skip)] to ensure clean comparison
        manifest.schema_version = crate::pure::migration::CURRENT_SCHEMA_VERSION;
        for spec in &mut manifest.specifications {
            spec.computed_status = crate::pure::task_machine::SpecificationStatus::default();
            spec._status_ignore = serde_json::Value::Null;
            for bp in &mut spec.blueprints {
                bp.computed_status = crate::pure::task_machine::BlueprintStatus::default();
                bp._status_ignore = serde_json::Value::Null;
                for task in &mut bp.tasks {
                    task.computed_status = crate::pure::task_machine::TaskStatus::default();
                    task.computed_phase = crate::pure::task_machine::PulsePhase::default();
                }
            }
        }

        // Prefix the key to guarantee it doesn't collide with known fields.
        let unique_extra_key = format!("extra_{extra_key}");
        let val = serde_json::Value::String(extra_value.clone());

        // Serialize the manifest to a JSON Value.
        let mut manifest_json = serde_json::to_value(&manifest).unwrap();

        // Inject the extra field at different levels
        if let Some(obj) = manifest_json.as_object_mut() {
            obj.insert(unique_extra_key.clone(), val.clone());
        }

        if let Some(config) = manifest_json.get_mut("config").and_then(|c| c.as_object_mut()) {
            config.insert(unique_extra_key.clone(), val.clone());

            if let Some(gates) = config.get_mut("gates").and_then(|g| g.as_object_mut()) {
                for (_, gate_val) in gates.iter_mut() {
                    if let Some(gate_obj) = gate_val.as_object_mut() {
                        gate_obj.insert(unique_extra_key.clone(), val.clone());
                    }
                }
            }
        }

        if let Some(specs) = manifest_json.get_mut("specifications").and_then(|s| s.as_array_mut()) {
            for spec_val in specs.iter_mut() {
                if let Some(spec_obj) = spec_val.as_object_mut() {
                    spec_obj.insert(unique_extra_key.clone(), val.clone());

                    if let Some(bps) = spec_obj.get_mut("blueprints").and_then(|b| b.as_array_mut()) {
                        for bp_val in bps.iter_mut() {
                            if let Some(bp_obj) = bp_val.as_object_mut() {
                                bp_obj.insert(unique_extra_key.clone(), val.clone());

                                if let Some(tasks) = bp_obj.get_mut("tasks").and_then(|t| t.as_array_mut()) {
                                    for task_val in tasks.iter_mut() {
                                        if let Some(task_obj) = task_val.as_object_mut() {
                                            task_obj.insert(unique_extra_key.clone(), val.clone());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Write the modified JSON to a temporary file.
        let temp = tempdir().unwrap();
        let manifest_path = temp.path().join("manifest.json");
        let json_str = serde_json::to_string(&manifest_json).unwrap();
        std::fs::write(&manifest_path, json_str).unwrap();

        // Attempt to deserialize the manifest from the JSON file using the registry reader layer.
        // It must succeed (does not crash / fail parser).
        let deserialized_res = read_manifest(&manifest_path, None);
        assert!(deserialized_res.is_ok(), "Deserialization failed with error: {:?}", deserialized_res.err());
        let deserialized = deserialized_res.unwrap();

        // Verify that the known fields match exactly the original manifest fields.
        // And that the injected fields are captured in the respective `extra` fields of the structs.

        // Check Manifest level
        assert_eq!(deserialized.project, manifest.project);
        assert_eq!(deserialized.version, manifest.version);
        assert_eq!(deserialized.schema_version, manifest.schema_version);
        assert_eq!(deserialized.vision, manifest.vision);
        assert_eq!(deserialized.production_schedule, manifest.production_schedule);
        assert_eq!(deserialized.extra.get(&unique_extra_key), Some(&val));

        // Check FacilityConfig level
        assert_eq!(deserialized.config.modularity, manifest.config.modularity);
        assert_eq!(deserialized.config.stack, manifest.config.stack);
        assert_eq!(deserialized.config.retention, manifest.config.retention);
        assert_eq!(deserialized.config.purity, manifest.config.purity);
        assert_eq!(deserialized.config.extra.get(&unique_extra_key), Some(&val));

        // Check GateDefinition level
        for (name, gate) in &manifest.config.gates {
            if let Some(deserialized_gate) = deserialized.config.gates.get(name) {
                assert_eq!(deserialized_gate.command, gate.command);
                match (deserialized_gate.threshold, gate.threshold) {
                    (Some(a), Some(b)) => assert!((a - b).abs() < f64::EPSILON || (a / b - 1.0).abs() < 1e-10, "threshold mismatch: {a} vs {b}"),
                    (None, None) => {}
                    _ => panic!("threshold mismatch: {:?} vs {:?}", deserialized_gate.threshold, gate.threshold),
                }
                assert_eq!(deserialized_gate.summary_line_pattern, gate.summary_line_pattern);
                assert_eq!(deserialized_gate.dependencies, gate.dependencies);
                assert_eq!(deserialized_gate.extra.get(&unique_extra_key), Some(&val));
            } else {
                panic!("Gate {name} missing in deserialized manifest config");
            }
        }

        // Check Specifications, Blueprints, Tasks levels
        assert_eq!(deserialized.specifications.len(), manifest.specifications.len());
        for (i, spec) in manifest.specifications.iter().enumerate() {
            let deserialized_spec = &deserialized.specifications[i];
            assert_eq!(deserialized_spec.id, spec.id);
            assert_eq!(deserialized_spec.title, spec.title);
            assert_eq!(deserialized_spec.version, spec.version);
            assert_eq!(deserialized_spec.extra.get(&unique_extra_key), Some(&val));

            assert_eq!(deserialized_spec.blueprints.len(), spec.blueprints.len());
            for (j, bp) in spec.blueprints.iter().enumerate() {
                let deserialized_bp = &deserialized_spec.blueprints[j];
                assert_eq!(deserialized_bp.id, bp.id);
                assert_eq!(deserialized_bp.title, bp.title);
                assert_eq!(deserialized_bp.extra.get(&unique_extra_key), Some(&val));

                assert_eq!(deserialized_bp.tasks.len(), bp.tasks.len());
                for (k, task) in bp.tasks.iter().enumerate() {
                    let deserialized_task = &deserialized_bp.tasks[k];
                    assert_eq!(deserialized_task.id, task.id);
                    assert_eq!(deserialized_task.title, task.title);
                    assert_eq!(deserialized_task.status, task.status);
                    assert_eq!(deserialized_task.depends_on, task.depends_on);
                    assert_eq!(deserialized_task.blocks, task.blocks);
                    assert_eq!(deserialized_task.extra.get(&unique_extra_key), Some(&val));
                }
            }
        }
    }
}

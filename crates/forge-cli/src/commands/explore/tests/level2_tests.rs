use super::*;

mod when_rendering_specification_tree {
    use super::*;

    #[test]
    fn should_render_all_blueprints_and_constituent_tasks_with_dependencies_and_blocks() {
        let spec = SpecificationEntry {
            id: "S0004".to_string(),
            title: "Agent Orchestration (The Anvil)".to_string(),
            computed_status: SpecificationStatus::Implementation,
            blueprints: vec![
                BlueprintEntry {
                    id: "B001".to_string(),
                    title: "Orchestrator Core".to_string(),
                    computed_status: BlueprintStatus::Implementation,
                    tasks: vec![
                        TaskEntry {
                            id: "T01".to_string(),
                            title: "Worker Spawner".to_string(),
                            computed_status: TaskStatus::Ready,
                            ..Default::default()
                        },
                        TaskEntry {
                            id: "T02".to_string(),
                            title: "Task Queue".to_string(),
                            computed_status: TaskStatus::InProgress,
                            computed_phase: PulsePhase::Implementation,
                            depends_on: vec!["T01".to_string()],
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                },
                BlueprintEntry {
                    id: "B002".to_string(),
                    title: "Supervision".to_string(),
                    computed_status: BlueprintStatus::Approved,
                    tasks: vec![TaskEntry {
                        id: "T03".to_string(),
                        title: "Fault Tolerant Monitor".to_string(),
                        computed_status: TaskStatus::Pending,
                        blocks: vec!["T04".to_string()],
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let output = render::render_specification_tree(&spec);

        // Header and spec status
        assert!(output.contains("Specification Detail: [S0004] Agent Orchestration (The Anvil)"));
        assert!(output.contains("Status: IMPLEMENTATION"));

        // Blueprint B001 and tasks
        assert!(output.contains("[B001] Orchestrator Core — IMPLEMENTATION"));
        assert!(output.contains("[T01] Worker Spawner: READY"));
        assert!(output.contains("[T02] Task Queue: IN_PROGRESS (IMPLEMENTATION)"));
        assert!(output.contains("depends_on: T01"));

        // Blueprint B002 (Approved) and tasks
        assert!(output.contains("[B002] Supervision — APPROVED"));
        assert!(output.contains("[T03] Fault Tolerant Monitor: PENDING"));
        assert!(output.contains("blocks: T04"));
    }
}

mod when_building_level2_choices {
    use super::*;

    #[test]
    fn should_build_ordered_choices_for_tasks_blueprints_spec_back_and_exit() {
        let spec = SpecificationEntry {
            id: "S0004".to_string(),
            title: "Agent Orchestration".to_string(),
            blueprints: vec![
                BlueprintEntry {
                    id: "B001".to_string(),
                    title: "Core".to_string(),
                    tasks: vec![TaskEntry {
                        id: "T01".to_string(),
                        title: "Worker".to_string(),
                        computed_status: TaskStatus::Ready,
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                BlueprintEntry {
                    id: "B002".to_string(),
                    title: "Monitor".to_string(),
                    tasks: vec![TaskEntry {
                        id: "T02".to_string(),
                        title: "Watchdog".to_string(),
                        computed_status: TaskStatus::Pending,
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let choices = model::build_level2_choices(&spec);

        assert_eq!(choices.len(), 7);
        assert_eq!(
            choices[0],
            model::Level2Choice::Inspect(model::ArtifactTarget::Task {
                specification_id: "S0004".to_string(),
                blueprint_id: "B001".to_string(),
                task_id: "T01".to_string(),
                title: "Worker".to_string(),
                status: TaskStatus::Ready,
            })
        );
        assert_eq!(
            choices[1],
            model::Level2Choice::Inspect(model::ArtifactTarget::Task {
                specification_id: "S0004".to_string(),
                blueprint_id: "B002".to_string(),
                task_id: "T02".to_string(),
                title: "Watchdog".to_string(),
                status: TaskStatus::Pending,
            })
        );
        assert_eq!(
            choices[2],
            model::Level2Choice::Inspect(model::ArtifactTarget::Blueprint {
                specification_id: "S0004".to_string(),
                blueprint_id: "B001".to_string(),
                title: "Core".to_string(),
            })
        );
        assert_eq!(
            choices[3],
            model::Level2Choice::Inspect(model::ArtifactTarget::Blueprint {
                specification_id: "S0004".to_string(),
                blueprint_id: "B002".to_string(),
                title: "Monitor".to_string(),
            })
        );
        assert_eq!(
            choices[4],
            model::Level2Choice::Inspect(model::ArtifactTarget::Specification {
                specification_id: "S0004".to_string(),
            })
        );
        assert_eq!(choices[5], model::Level2Choice::Back);
        assert_eq!(choices[6], model::Level2Choice::Exit);
    }
}

mod when_navigating_level2_interaction {
    use super::*;

    #[test]
    fn should_drill_down_to_level2_and_return_to_level1_on_back_choice() {
        let temp = tempdir().unwrap();
        let spec = SpecificationEntry {
            id: "S0004".to_string(),
            title: "Agent Orchestration".to_string(),
            computed_status: SpecificationStatus::Implementation,
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                title: "Core".to_string(),
                computed_status: BlueprintStatus::Implementation,
                tasks: vec![TaskEntry {
                    id: "T01".to_string(),
                    title: "Worker".to_string(),
                    status: TaskStatus::Ready,
                    computed_status: TaskStatus::Ready,
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };

        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "1.0.0".to_string(),
            specifications: vec![spec],
            ..Default::default()
        };
        write_test_manifest(temp.path(), &manifest);

        // Sequence:
        // 1. Level 1: select index 0 (S0004)
        // 2. Level 2: select Back (index 3: T01, B001, Spec, Back, Exit)
        // 3. Level 1: select Exit (index 2: S0004, Toggle, Exit)
        let mut prompter = ScriptedPrompter::new(vec![Some(0), Some(3), Some(2)]);
        let mut buffer = Vec::new();

        let result = run_with_writer_and_prompter(
            temp.path().to_path_buf(),
            None,
            false,
            &mut buffer,
            &mut prompter,
        );

        assert!(result.is_ok());

        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Specification Detail: [S0004] Agent Orchestration"));
        assert!(output.contains("[B001] Core — IMPLEMENTATION"));
        assert!(output.contains("[T01] Worker: READY"));

        assert_eq!(prompter.recorded_prompts.len(), 3);
        assert_eq!(
            prompter.recorded_prompts[0],
            "Select a specification to explore (Esc/q to exit)"
        );
        assert_eq!(
            prompter.recorded_prompts[1],
            "Inspect artifact or navigate"
        );
        assert_eq!(
            prompter.recorded_prompts[2],
            "Select a specification to explore (Esc/q to exit)"
        );
    }

    #[test]
    fn should_skip_level1_when_spec_id_passed_directly_and_exit_cleanly() {
        let temp = tempdir().unwrap();
        let spec = SpecificationEntry {
            id: "S0004".to_string(),
            title: "Agent Orchestration".to_string(),
            computed_status: SpecificationStatus::Implementation,
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                title: "Core".to_string(),
                computed_status: BlueprintStatus::Implementation,
                tasks: vec![TaskEntry {
                    id: "T01".to_string(),
                    title: "Worker".to_string(),
                    status: TaskStatus::Ready,
                    computed_status: TaskStatus::Ready,
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };

        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "1.0.0".to_string(),
            specifications: vec![spec],
            ..Default::default()
        };
        write_test_manifest(temp.path(), &manifest);

        // Direct S0004: prompter chooses Exit (index 4)
        let mut prompter = ScriptedPrompter::new(vec![Some(4)]);
        let mut buffer = Vec::new();

        let result = run_with_writer_and_prompter(
            temp.path().to_path_buf(),
            Some("S0004".to_string()),
            false,
            &mut buffer,
            &mut prompter,
        );

        assert!(result.is_ok());

        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Specification Detail: [S0004] Agent Orchestration"));
        assert!(!output.contains("Showing: Active Specifications"));

        assert_eq!(prompter.recorded_prompts.len(), 1);
        assert_eq!(
            prompter.recorded_prompts[0],
            "Inspect artifact or navigate"
        );
    }
}

mod when_formatting_level2_choice_labels {
    use super::*;

    #[test]
    fn should_format_all_variants_conforming_to_wireframe_and_ears() {
        let task_choice = model::Level2Choice::Inspect(model::ArtifactTarget::Task {
            specification_id: "S0022".to_string(),
            blueprint_id: "B001".to_string(),
            task_id: "T01".to_string(),
            title: "Ed25519 Key Generation".to_string(),
            status: TaskStatus::Ready,
        });
        assert_eq!(
            render::format_level2_choice_label(&task_choice),
            "📖 Task [B001-T01] Ed25519 Key Generation (READY)"
        );

        let bp_choice = model::Level2Choice::Inspect(model::ArtifactTarget::Blueprint {
            specification_id: "S0022".to_string(),
            blueprint_id: "B001".to_string(),
            title: "Identity Core".to_string(),
        });
        assert_eq!(
            render::format_level2_choice_label(&bp_choice),
            "📐 Blueprint [B001] Identity Core"
        );

        let spec_choice = model::Level2Choice::Inspect(model::ArtifactTarget::Specification {
            specification_id: "S0022".to_string(),
        });
        assert_eq!(
            render::format_level2_choice_label(&spec_choice),
            "📜 Specification [S0022] Document (specification.md)"
        );

        assert_eq!(
            render::format_level2_choice_label(&model::Level2Choice::Back),
            "<- Back to Specifications"
        );
        assert_eq!(
            render::format_level2_choice_label(&model::Level2Choice::Exit),
            "Exit"
        );
    }
}

mod when_rendering_specification_tree_edge_cases {
    use super::*;

    #[test]
    fn should_render_specification_with_zero_blueprints() {
        let spec = SpecificationEntry {
            id: "S0001".to_string(),
            title: "Empty Spec".to_string(),
            computed_status: SpecificationStatus::Draft,
            blueprints: vec![],
            ..Default::default()
        };

        let output = render::render_specification_tree(&spec);
        assert!(output.contains("Specification Detail: [S0001] Empty Spec"));
        assert!(output.contains("Status: DRAFT [□□□□□□□□□□] 0% (0/0 completed)"));
    }

    #[test]
    fn should_render_blueprint_with_zero_tasks() {
        let spec = SpecificationEntry {
            id: "S0002".to_string(),
            title: "No Task Spec".to_string(),
            computed_status: SpecificationStatus::Proposed,
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                title: "Planning BP".to_string(),
                computed_status: BlueprintStatus::Proposed,
                tasks: vec![],
                ..Default::default()
            }],
            ..Default::default()
        };

        let output = render::render_specification_tree(&spec);
        assert!(output.contains("Specification Detail: [S0002] No Task Spec"));
        assert!(output.contains("[B001] Planning BP — PROPOSED"));
        assert!(output.contains("[□□□□□□□□□□] 0% (0/0 completed)"));
    }
}

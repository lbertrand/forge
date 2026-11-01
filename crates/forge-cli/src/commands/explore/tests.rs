use super::*;
use forge_core::pure::task_machine::TaskStatus;
use forge_core::registry::{BlueprintEntry, Manifest, SpecificationEntry, manifest::TaskEntry};
use tempfile::tempdir;

fn write_test_manifest(root: &std::path::Path, manifest: &Manifest) {
    let registry_dir = root.join("forge/registry");
    std::fs::create_dir_all(&registry_dir).unwrap();
    let json = serde_json::to_string_pretty(manifest).unwrap();
    std::fs::write(registry_dir.join("manifest.json"), json).unwrap();
}

mod when_parsing_cli_arguments {
    use crate::cli::{Cli, Commands};
    use clap::Parser;

    #[test]
    fn should_parse_explore_subcommand_with_default_arguments() {
        let cli = Cli::try_parse_from(["forge", "explore"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::Explore {
                specification_id: None,
                all: false,
            }
        ));
    }

    #[test]
    fn should_parse_explore_subcommand_with_spec_id_and_all_flag() {
        let cli = Cli::try_parse_from(["forge", "explore", "--all", "S0025"]).unwrap();
        match cli.command {
            Commands::Explore {
                specification_id,
                all,
            } => {
                assert_eq!(specification_id.as_deref(), Some("S0025"));
                assert!(all);
            }
            _ => panic!("Expected Commands::Explore"),
        }
    }

    #[test]
    fn should_parse_explore_subcommand_with_short_all_flag() {
        let cli = Cli::try_parse_from(["forge", "explore", "-a", "S0001"]).unwrap();
        match cli.command {
            Commands::Explore {
                specification_id,
                all,
            } => {
                assert_eq!(specification_id.as_deref(), Some("S0001"));
                assert!(all);
            }
            _ => panic!("Expected Commands::Explore"),
        }
    }
}

mod when_manifest_is_missing {
    use super::*;

    #[test]
    fn should_return_error_instructing_user_to_run_init() {
        let temp = tempdir().unwrap();
        let mut buffer = Vec::new();
        let mut prompter = ScriptedPrompter::new(vec![]);

        let result = run_with_writer_and_prompter(
            temp.path().to_path_buf(),
            None,
            false,
            &mut buffer,
            &mut prompter,
        );

        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(err.contains("Manifest not found in forge/registry/. Run 'forge init' first."));
    }
}

mod when_manifest_has_no_specifications {
    use super::*;

    #[test]
    fn should_output_empty_state_and_return_without_polling_prompter() {
        let temp = tempdir().unwrap();
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "1.0.0".to_string(),
            specifications: vec![],
            ..Default::default()
        };
        write_test_manifest(temp.path(), &manifest);

        let mut buffer = Vec::new();
        let mut prompter = ScriptedPrompter::new(vec![]);

        let result = run_with_writer_and_prompter(
            temp.path().to_path_buf(),
            None,
            false,
            &mut buffer,
            &mut prompter,
        );

        assert!(result.is_ok());
        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("No specifications found in manifest."));
        assert!(prompter.recorded_prompts.is_empty());
        assert!(prompter.recorded_items.is_empty());
    }
}

mod when_specification_id_is_provided {
    use super::*;

    #[test]
    fn should_return_error_when_spec_id_not_found() {
        let temp = tempdir().unwrap();
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "1.0.0".to_string(),
            specifications: vec![],
            ..Default::default()
        };
        write_test_manifest(temp.path(), &manifest);

        let mut buffer = Vec::new();
        let mut prompter = ScriptedPrompter::new(vec![]);

        let result = run_with_writer_and_prompter(
            temp.path().to_path_buf(),
            Some("S9999".to_string()),
            false,
            &mut buffer,
            &mut prompter,
        );

        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(err.contains("Specification 'S9999' not found in manifest"));
    }

    #[test]
    fn should_succeed_when_spec_id_exists_without_polling_level1_prompter() {
        let temp = tempdir().unwrap();
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "1.0.0".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0025".to_string(),
                title: "Interactive Explorer".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        write_test_manifest(temp.path(), &manifest);

        let mut buffer = Vec::new();
        let mut prompter = ScriptedPrompter::new(vec![]);

        let result = run_with_writer_and_prompter(
            temp.path().to_path_buf(),
            Some("S0025".to_string()),
            false,
            &mut buffer,
            &mut prompter,
        );

        assert!(result.is_ok());
        assert!(prompter.recorded_prompts.is_empty());
        assert!(prompter.recorded_items.is_empty());
    }
}

mod when_interactive_selection_runs {
    use super::*;

    #[test]
    fn should_terminate_cleanly_on_user_cancellation() {
        let temp = tempdir().unwrap();
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "1.0.0".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0025".to_string(),
                title: "Interactive Explorer".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        write_test_manifest(temp.path(), &manifest);

        let mut prompter = ScriptedPrompter::new(vec![None]);
        let mut buffer = Vec::new();

        let result = run_with_writer_and_prompter(
            temp.path().to_path_buf(),
            None,
            false,
            &mut buffer,
            &mut prompter,
        );

        assert!(result.is_ok());
        assert_eq!(prompter.recorded_prompts.len(), 1);
        assert_eq!(
            prompter.recorded_prompts[0],
            "Select a specification to explore (Esc/q to exit)"
        );
        assert_eq!(prompter.recorded_items.len(), 1);
        assert_eq!(prompter.recorded_items[0].len(), 3); // spec, toggle, exit
    }

    #[test]
    fn should_terminate_cleanly_on_exit_selection() {
        let temp = tempdir().unwrap();
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "1.0.0".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0025".to_string(),
                title: "Interactive Explorer".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        write_test_manifest(temp.path(), &manifest);

        // Choices: [0]: S0025, [1]: ToggleShowAll, [2]: Exit
        let mut prompter = ScriptedPrompter::new(vec![Some(2)]);
        let mut buffer = Vec::new();

        let result = run_with_writer_and_prompter(
            temp.path().to_path_buf(),
            None,
            false,
            &mut buffer,
            &mut prompter,
        );

        assert!(result.is_ok());
        assert_eq!(prompter.recorded_prompts.len(), 1);
        assert_eq!(prompter.recorded_items[0][2], "Exit");
    }

    #[test]
    fn should_terminate_cleanly_on_spec_selection() {
        let temp = tempdir().unwrap();
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "1.0.0".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0025".to_string(),
                title: "Interactive Explorer".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        write_test_manifest(temp.path(), &manifest);

        // Select spec at index 0 (T02 drilldown target)
        let mut prompter = ScriptedPrompter::new(vec![Some(0)]);
        let mut buffer = Vec::new();

        let result = run_with_writer_and_prompter(
            temp.path().to_path_buf(),
            None,
            false,
            &mut buffer,
            &mut prompter,
        );

        assert!(result.is_ok());
        assert_eq!(prompter.recorded_prompts.len(), 1);
    }

    #[test]
    fn should_toggle_show_all_and_refresh_menu_items_with_progress_and_counts() {
        let temp = tempdir().unwrap();

        let s_active = SpecificationEntry {
            id: "S0025".to_string(),
            title: "Interactive Explorer".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                tasks: vec![TaskEntry {
                    id: "T01".to_string(),
                    status: TaskStatus::Ready,
                    computed_status: TaskStatus::Ready,
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };

        let s_verified = SpecificationEntry {
            id: "S0001".to_string(),
            title: "Facility Foundation".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                tasks: vec![TaskEntry {
                    id: "T01".to_string(),
                    status: TaskStatus::Completed,
                    computed_status: TaskStatus::Completed,
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };

        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "1.0.0".to_string(),
            specifications: vec![s_active, s_verified],
            ..Default::default()
        };
        write_test_manifest(temp.path(), &manifest);

        // Initial menu (show_all = false):
        // [0]: S0025
        // [1]: ToggleShowAll ("Show Verified / Archived Specifications (1)")
        // [2]: Exit
        //
        // Refreshed menu (show_all = true):
        // [0]: S0025
        // [1]: S0001
        // [2]: ToggleShowAll ("Hide Verified / Archived Specifications")
        // [3]: Exit
        let mut prompter = ScriptedPrompter::new(vec![Some(1), Some(3)]);
        let mut buffer = Vec::new();

        let result = run_with_writer_and_prompter(
            temp.path().to_path_buf(),
            None,
            false,
            &mut buffer,
            &mut prompter,
        );

        assert!(result.is_ok());

        // Verify writer output contains both phase headers
        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Showing: Active Specifications (1 active, 1 verified hidden)"));
        assert!(output.contains("Showing: All Specifications (1 active, 1 verified)"));

        // Verify interactive prompts and refreshed items
        assert_eq!(prompter.recorded_prompts.len(), 2);
        assert_eq!(
            prompter.recorded_prompts[0],
            "Select a specification to explore (Esc/q to exit)"
        );
        assert_eq!(
            prompter.recorded_prompts[1],
            "Select a specification to explore (Esc/q to exit)"
        );

        // Check initial items passed to select()
        assert_eq!(prompter.recorded_items.len(), 2);
        let initial_items = &prompter.recorded_items[0];
        assert_eq!(initial_items.len(), 3);
        assert!(initial_items[0].contains("[S0025] Interactive Explorer"));
        assert!(initial_items[0].contains("[□□□□□□□□□□] 0% (0/1 done • 1 ready • 1 blueprint)"));
        assert_eq!(
            initial_items[1],
            "Show Verified / Archived Specifications (1)"
        );
        assert_eq!(initial_items[2], "Exit");

        // Check refreshed items passed to select() after toggle
        let refreshed_items = &prompter.recorded_items[1];
        assert_eq!(refreshed_items.len(), 4);
        assert!(refreshed_items[0].contains("[S0025] Interactive Explorer"));
        assert!(refreshed_items[1].contains("[S0001] Facility Foundation"));
        assert!(refreshed_items[1].contains("[■■■■■■■■■■] 100% (1/1 done • 1 blueprint)"));
        assert_eq!(
            refreshed_items[2],
            "Hide Verified / Archived Specifications"
        );
        assert_eq!(refreshed_items[3], "Exit");
    }
}

use super::*;
use crate::commands::explore::model::ArtifactTarget;
use forge_core::pure::task_machine::{BlueprintStatus, SpecificationStatus, TaskStatus};
use forge_core::registry::{BlueprintEntry, Manifest, SpecificationEntry, manifest::TaskEntry};
use tempfile::tempdir;

mod when_rendering_artifact_view {
    use super::*;

    #[test]
    fn should_render_task_definition_with_framed_header_when_content_is_present() {
        let target = ArtifactTarget::Task {
            specification_id: "S0022".to_string(),
            blueprint_id: "B001".to_string(),
            task_id: "T01".to_string(),
            title: "Ed25519 Key Generation".to_string(),
            status: TaskStatus::Ready,
        };

        let markdown = "# T01: Ephemeral Ed25519 Key Generation\n\nTask details.";
        let output = render::render_artifact_view(&target, Some(markdown));

        assert!(output.contains("Task [S0022-B001-T01]"));
        assert!(output.contains("Ed25519 Key Generation"));
        assert!(output.contains("READY"));
        assert!(output.contains("═"));
        assert!(output.contains(markdown));
    }

    #[test]
    fn should_render_blueprint_with_framed_header_when_content_is_present() {
        let target = ArtifactTarget::Blueprint {
            specification_id: "S0022".to_string(),
            blueprint_id: "B001".to_string(),
            title: "Identity Core".to_string(),
        };

        let markdown = "# B001: Identity Core\n\nBlueprint details.";
        let output = render::render_artifact_view(&target, Some(markdown));

        assert!(output.contains("Blueprint [S0022-B001]"));
        assert!(output.contains("Identity Core"));
        assert!(output.contains(markdown));
    }

    #[test]
    fn should_render_specification_with_framed_header_when_content_is_present() {
        let target = ArtifactTarget::Specification {
            specification_id: "S0022".to_string(),
        };

        let markdown = "# S0022: Stateless MCP 2.0\n\nSpecification document.";
        let output = render::render_artifact_view(&target, Some(markdown));

        assert!(output.contains("Specification [S0022]"));
        assert!(output.contains(markdown));
    }

    #[test]
    fn should_render_actionable_warning_when_content_is_absent() {
        let target = ArtifactTarget::Task {
            specification_id: "S0022".to_string(),
            blueprint_id: "B001".to_string(),
            task_id: "T02".to_string(),
            title: "Stateless Request Authenticator".to_string(),
            status: TaskStatus::Pending,
        };

        let output = render::render_artifact_view(&target, None);

        assert!(output.contains("Warning:"));
        assert!(output.contains("Missing definition file on disk"));
        assert!(output.contains("Task [S0022-B001-T02]"));
        assert!(
            output.contains("forge/registry/specifications/S0022/blueprints/B001/tasks/T02.md")
        );
    }
}

mod when_inspecting_artifact_interaction {
    use super::*;

    fn create_test_workspace_with_spec_files(root: &std::path::Path) {
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "1.0.0".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0022".to_string(),
                title: "Stateless MCP 2.0".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        write_test_manifest(root, &manifest);

        let spec_dir = root.join("forge/registry/specifications/S0022");
        let task_dir = spec_dir.join("blueprints/B001/tasks");
        std::fs::create_dir_all(&task_dir).unwrap();

        std::fs::write(
            spec_dir.join("specification.md"),
            "# S0022: Stateless MCP 2.0\nSpecification markdown body.",
        )
        .unwrap();

        std::fs::write(
            spec_dir.join("blueprints/B001/blueprint.md"),
            "# B001: Identity Core\nBlueprint markdown body.",
        )
        .unwrap();

        std::fs::write(
            task_dir.join("T01.md"),
            "# T01: Ephemeral Ed25519 Key Generation\nTask markdown body.",
        )
        .unwrap();
    }

    #[test]
    fn should_render_task_definition_and_return_back_on_back_choice() {
        let temp = tempdir().unwrap();
        create_test_workspace_with_spec_files(temp.path());

        let target = ArtifactTarget::Task {
            specification_id: "S0022".to_string(),
            blueprint_id: "B001".to_string(),
            task_id: "T01".to_string(),
            title: "Ed25519 Key Generation".to_string(),
            status: TaskStatus::Ready,
        };

        let mut prompter = ScriptedPrompter::new(vec![Some(0)]); // 0: <- Back to Specification
        let mut buffer = Vec::new();

        let outcome = inspect_artifact(temp.path(), &target, &mut buffer, &mut prompter).unwrap();
        assert_eq!(outcome, Level3Outcome::Back);

        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Task [S0022-B001-T01]"));
        assert!(output.contains("Task markdown body."));

        assert_eq!(prompter.recorded_prompts.len(), 1);
        assert_eq!(
            prompter.recorded_items[0],
            vec!["<- Back to Specification", "Exit"]
        );
    }

    #[test]
    fn should_render_blueprint_and_return_back_on_esc() {
        let temp = tempdir().unwrap();
        create_test_workspace_with_spec_files(temp.path());

        let target = ArtifactTarget::Blueprint {
            specification_id: "S0022".to_string(),
            blueprint_id: "B001".to_string(),
            title: "Identity Core".to_string(),
        };

        let mut prompter = ScriptedPrompter::new(vec![None]); // Esc / None
        let mut buffer = Vec::new();

        let outcome = inspect_artifact(temp.path(), &target, &mut buffer, &mut prompter).unwrap();
        assert_eq!(outcome, Level3Outcome::Back);

        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Blueprint [S0022-B001]"));
        assert!(output.contains("Blueprint markdown body."));
    }

    #[test]
    fn should_render_specification_and_return_exit_on_exit_choice() {
        let temp = tempdir().unwrap();
        create_test_workspace_with_spec_files(temp.path());

        let target = ArtifactTarget::Specification {
            specification_id: "S0022".to_string(),
        };

        let mut prompter = ScriptedPrompter::new(vec![Some(1)]); // 1: Exit
        let mut buffer = Vec::new();

        let outcome = inspect_artifact(temp.path(), &target, &mut buffer, &mut prompter).unwrap();
        assert_eq!(outcome, Level3Outcome::Exit);

        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Specification [S0022]"));
        assert!(output.contains("Specification markdown body."));
    }

    #[test]
    fn should_render_actionable_warning_when_file_is_missing_and_return_back() {
        let temp = tempdir().unwrap();
        let target = ArtifactTarget::Task {
            specification_id: "S0022".to_string(),
            blueprint_id: "B001".to_string(),
            task_id: "T02".to_string(),
            title: "Stateless Request Authenticator".to_string(),
            status: TaskStatus::Pending,
        };

        let mut prompter = ScriptedPrompter::new(vec![Some(0)]);
        let mut buffer = Vec::new();

        let outcome = inspect_artifact(temp.path(), &target, &mut buffer, &mut prompter).unwrap();
        assert_eq!(outcome, Level3Outcome::Back);

        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Warning:"));
        assert!(output.contains("Missing definition file on disk"));
        assert!(
            output.contains("forge/registry/specifications/S0022/blueprints/B001/tasks/T02.md")
        );
    }
}

mod when_navigating_level3_walkthrough {
    use super::*;

    fn setup_walkthrough_workspace(root: &std::path::Path) {
        let spec_dir = root.join("forge/registry/specifications/S0022");
        let task_dir = spec_dir.join("blueprints/B001/tasks");
        std::fs::create_dir_all(&task_dir).unwrap();

        std::fs::write(
            spec_dir.join("specification.md"),
            "# S0022: Stateless MCP 2.0\nSpecification document content.",
        )
        .unwrap();

        std::fs::write(
            spec_dir.join("blueprints/B001/blueprint.md"),
            "# B001: Core Architecture\nBlueprint document content.",
        )
        .unwrap();

        std::fs::write(
            task_dir.join("T01.md"),
            "# T01: Ephemeral Ed25519 Key Generation\nTask 01 detailed definition body.",
        )
        .unwrap();
        // Notice: T02.md is intentionally omitted to verify missing-file recovery

        let spec = SpecificationEntry {
            id: "S0022".to_string(),
            title: "Stateless MCP 2.0 & Cryptographic Identity".to_string(),
            computed_status: SpecificationStatus::Implementation,
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                title: "Stateless MCP 2.0 Core".to_string(),
                computed_status: BlueprintStatus::Implementation,
                tasks: vec![
                    TaskEntry {
                        id: "T01".to_string(),
                        title: "Ephemeral Ed25519 Key Generation".to_string(),
                        status: TaskStatus::Ready,
                        computed_status: TaskStatus::Ready,
                        ..Default::default()
                    },
                    TaskEntry {
                        id: "T02".to_string(),
                        title: "Stateless Request Authenticator".to_string(),
                        status: TaskStatus::Pending,
                        computed_status: TaskStatus::Pending,
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        };

        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "1.0.0".to_string(),
            production_schedule: Some(vec!["S0022".to_string()]),
            specifications: vec![spec],
            ..Default::default()
        };

        write_test_manifest(root, &manifest);
    }

    #[test]
    fn should_execute_end_to_end_walkthrough_across_level1_to_level3_and_exit() {
        let temp = tempdir().unwrap();
        setup_walkthrough_workspace(temp.path());

        // Navigation flow:
        // Level 1:
        //   index 0: SelectSpec(S0022)
        // Level 2:
        //   choices: [Task T01 (0), Task T02 (1), BP B001 (2), Spec S0022 (3), Back (4), Exit (5)]
        //   select index 0 (Task T01)
        // Level 3:
        //   choices: [<- Back to Specification (0), Exit (1)]
        //   select index 0 (<- Back to Specification)
        // Level 2:
        //   select index 5 (Exit)
        let mut prompter = ScriptedPrompter::new(vec![Some(0), Some(0), Some(0), Some(5)]);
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
        assert!(output.contains("Specification Detail: [S0022] Stateless MCP 2.0"));
        assert!(output.contains("[B001] Stateless MCP 2.0 Core"));
        assert!(output.contains("[T01] Ephemeral Ed25519 Key Generation: READY"));
        assert!(output.contains("Task [S0022-B001-T01]"));
        assert!(output.contains("Task 01 detailed definition body."));
    }

    #[test]
    fn should_recover_gracefully_when_task_file_is_missing_in_walkthrough() {
        let temp = tempdir().unwrap();
        setup_walkthrough_workspace(temp.path());

        // Navigation flow:
        // Level 1: select index 0 (S0022)
        // Level 2: select index 1 (Task T02 - missing markdown)
        // Level 3: select index 0 (<- Back to Specification)
        // Level 2: select index 4 (<- Back to Specifications)
        // Level 1: select index 2 (Exit)
        let mut prompter = ScriptedPrompter::new(vec![Some(0), Some(1), Some(0), Some(4), Some(2)]);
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
        assert!(output.contains("Warning:"));
        assert!(output.contains("Missing definition file on disk for Task [S0022-B001-T02]"));
        assert!(
            output.contains("forge/registry/specifications/S0022/blueprints/B001/tasks/T02.md")
        );
        assert!(output.contains("Specification Detail: [S0022] Stateless MCP 2.0"));
    }
}

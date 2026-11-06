use super::*;
use crate::commands::explore::model::{SpecSummary, TaskCounts};
use forge_core::pure::task_machine::SpecificationStatus;
use forge_core::registry::{Manifest, SpecificationEntry};

mod when_formatting_level1_spec_label {
    use super::*;

    #[test]
    fn should_format_spec_with_zero_tasks() {
        let summary = SpecSummary {
            id: "S0001".to_string(),
            title: "Empty Spec".to_string(),
            status: SpecificationStatus::Proposed,
            blueprint_count: 1,
            task_counts: TaskCounts::default(),
        };
        let label = render::format_level1_spec_label(&summary);
        let expected_line1 = "[S0001] Empty Spec — PROPOSED";
        let expected_line2 = "          [□□□□□□□□□□] 0% (0/0 done • 1 blueprint)";
        assert_eq!(label, format!("{expected_line1}\n{expected_line2}"));
    }

    #[test]
    fn should_format_spec_with_progress_and_plural_blueprints() {
        let summary = SpecSummary {
            id: "S0025".to_string(),
            title: "Interactive Explorer".to_string(),
            status: SpecificationStatus::Implementation,
            blueprint_count: 2,
            task_counts: TaskCounts {
                total: 8,
                completed: 2,
                ready: 2,
                in_progress: 1,
                pending: 3,
                other_active: 0,
            },
        };
        let label = render::format_level1_spec_label(&summary);
        let expected_line1 = "[S0025] Interactive Explorer — IMPLEMENTATION";
        let expected_line2 = "          [■■□□□□□□□□] 25% (2/8 done • 2 ready • 1 in progress • 3 pending • 2 blueprints)";
        assert_eq!(label, format!("{expected_line1}\n{expected_line2}"));
    }

    #[test]
    fn should_format_fully_completed_spec() {
        let summary = SpecSummary {
            id: "S0002".to_string(),
            title: "Facility Core".to_string(),
            status: SpecificationStatus::Verified,
            blueprint_count: 1,
            task_counts: TaskCounts {
                total: 4,
                completed: 4,
                ready: 0,
                in_progress: 0,
                pending: 0,
                other_active: 0,
            },
        };
        let label = render::format_level1_spec_label(&summary);
        let expected_line1 = "[S0002] Facility Core — VERIFIED";
        let expected_line2 = "          [■■■■■■■■■■] 100% (4/4 done • 1 blueprint)";
        assert_eq!(label, format!("{expected_line1}\n{expected_line2}"));
    }

    #[test]
    fn should_format_spec_with_other_active_tasks() {
        let summary = SpecSummary {
            id: "S0003".to_string(),
            title: "Refactor".to_string(),
            status: SpecificationStatus::Implementation,
            blueprint_count: 1,
            task_counts: TaskCounts {
                total: 5,
                completed: 1,
                ready: 1,
                in_progress: 1,
                pending: 1,
                other_active: 1,
            },
        };
        let label = render::format_level1_spec_label(&summary);
        assert!(label.contains("1 other"));
        assert!(label.contains("20%"));
    }
}

mod when_formatting_level1_toggle_label {
    use super::*;

    #[test]
    fn should_return_hide_label_when_show_all_is_true() {
        assert_eq!(
            render::format_level1_toggle_label(3, true),
            "Hide Verified / Archived Specifications"
        );
        assert_eq!(
            render::format_level1_toggle_label(0, true),
            "Hide Verified / Archived Specifications"
        );
    }

    #[test]
    fn should_return_show_label_with_count_when_show_all_is_false_and_verified_specs_exist() {
        assert_eq!(
            render::format_level1_toggle_label(2, false),
            "Show Verified / Archived Specifications (2)"
        );
    }

    #[test]
    fn should_return_show_label_without_count_when_zero_verified_specs_exist() {
        assert_eq!(
            render::format_level1_toggle_label(0, false),
            "Show Verified / Archived Specifications"
        );
    }
}

mod when_rendering_level1_header {
    use super::*;

    #[test]
    fn should_render_active_header_when_show_all_is_false() {
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.2.0".to_string(),
            specifications: vec![
                SpecificationEntry {
                    id: "S0001".to_string(),
                    computed_status: SpecificationStatus::Verified,
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S0025".to_string(),
                    computed_status: SpecificationStatus::Implementation,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let header = render::render_level1_header(&manifest, false);
        let plain = console::strip_ansi_codes(&header);
        assert!(plain.contains("Forge Specification Explorer:"));
        assert!(plain.contains("Forge (v0.2.0)"));
        assert!(plain.contains("Showing: Active Specifications (1 active, 1 verified hidden)"));
    }

    #[test]
    fn should_render_all_header_when_show_all_is_true() {
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.2.0".to_string(),
            specifications: vec![
                SpecificationEntry {
                    id: "S0001".to_string(),
                    computed_status: SpecificationStatus::Verified,
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S0025".to_string(),
                    computed_status: SpecificationStatus::Implementation,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let header = render::render_level1_header(&manifest, true);
        let plain = console::strip_ansi_codes(&header);
        assert!(plain.contains("Showing: All Specifications (1 active, 1 verified)"));
    }
}

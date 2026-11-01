use super::model::{SpecSummary, is_active_specification_status};
use console::style;
use forge_core::pure::task_machine::SpecificationStatus;
use forge_core::registry::Manifest;
use std::fmt::Write;

pub fn render_level1_header(manifest: &Manifest, show_all: bool) -> String {
    let mut active_count = 0;
    let mut verified_count = 0;

    for spec in &manifest.specifications {
        let status = if spec.computed_status != SpecificationStatus::default() {
            spec.computed_status
        } else {
            spec.compute_status()
        };
        if is_active_specification_status(status) {
            active_count += 1;
        } else {
            verified_count += 1;
        }
    }

    let mut out = String::new();
    let _ = writeln!(
        &mut out,
        "{} {} (v{})",
        style("Forge Specification Explorer:").bold().cyan(),
        style(&manifest.project).bold(),
        manifest.version
    );

    if show_all {
        let _ = writeln!(
            &mut out,
            "Showing: All Specifications ({active_count} active, {verified_count} verified)\n"
        );
    } else {
        let _ = writeln!(
            &mut out,
            "Showing: Active Specifications ({active_count} active, {verified_count} verified hidden)\n"
        );
    }

    out
}

pub fn format_level1_spec_label(summary: &SpecSummary) -> String {
    let line1 = format!("[{}] {} — {}", summary.id, summary.title, summary.status);

    let total = summary.total();
    let completed = summary.completed();
    let (bar, percentage) = if total == 0 {
        ("[□□□□□□□□□□]".to_string(), 0)
    } else {
        let done = completed.min(total);
        let percentage = (done as f64 / total as f64 * 100.0) as usize;
        let width = 10;
        let filled = (done * width) / total;
        let empty = width - filled;
        (
            format!("[{}{}]", "■".repeat(filled), "□".repeat(empty)),
            percentage,
        )
    };

    let mut breakdown = Vec::new();
    breakdown.push(format!("{completed}/{total} done"));
    if summary.ready() > 0 {
        breakdown.push(format!("{} ready", summary.ready()));
    }
    if summary.in_progress() > 0 {
        breakdown.push(format!("{} in progress", summary.in_progress()));
    }
    if summary.pending() > 0 {
        breakdown.push(format!("{} pending", summary.pending()));
    }
    if summary.other_active() > 0 {
        breakdown.push(format!("{} other", summary.other_active()));
    }
    if summary.blueprint_count == 1 {
        breakdown.push("1 blueprint".to_string());
    } else {
        breakdown.push(format!("{} blueprints", summary.blueprint_count));
    }

    let line2 = format!("          {bar} {percentage}% ({})", breakdown.join(" • "));
    format!("{line1}\n{line2}")
}

pub fn format_level1_toggle_label(verified_count: usize, show_all: bool) -> String {
    if show_all {
        "Hide Verified / Archived Specifications".to_string()
    } else if verified_count > 0 {
        format!("Show Verified / Archived Specifications ({verified_count})")
    } else {
        "Show Verified / Archived Specifications".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::explore::model::TaskCounts;
    use forge_core::registry::SpecificationEntry;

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
            let label = format_level1_spec_label(&summary);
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
            let label = format_level1_spec_label(&summary);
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
            let label = format_level1_spec_label(&summary);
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
            let label = format_level1_spec_label(&summary);
            assert!(label.contains("1 other"));
            assert!(label.contains("20%"));
        }
    }

    mod when_formatting_level1_toggle_label {
        use super::*;

        #[test]
        fn should_return_hide_label_when_show_all_is_true() {
            assert_eq!(
                format_level1_toggle_label(3, true),
                "Hide Verified / Archived Specifications"
            );
            assert_eq!(
                format_level1_toggle_label(0, true),
                "Hide Verified / Archived Specifications"
            );
        }

        #[test]
        fn should_return_show_label_with_count_when_show_all_is_false_and_verified_specs_exist() {
            assert_eq!(
                format_level1_toggle_label(2, false),
                "Show Verified / Archived Specifications (2)"
            );
        }

        #[test]
        fn should_return_show_label_without_count_when_zero_verified_specs_exist() {
            assert_eq!(
                format_level1_toggle_label(0, false),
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

            let header = render_level1_header(&manifest, false);
            assert!(header.contains("Forge Specification Explorer:"));
            assert!(header.contains("Forge (v0.2.0)"));
            assert!(
                header.contains("Showing: Active Specifications (1 active, 1 verified hidden)")
            );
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

            let header = render_level1_header(&manifest, true);
            assert!(header.contains("Showing: All Specifications (1 active, 1 verified)"));
        }
    }
}

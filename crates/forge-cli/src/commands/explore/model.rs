use forge_core::pure::task_machine::{SpecificationStatus, TaskStatus};
use forge_core::registry::{Manifest, SpecificationEntry};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TaskCounts {
    pub total: usize,
    pub completed: usize,
    pub ready: usize,
    pub in_progress: usize,
    pub pending: usize,
    pub other_active: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Level1Choice {
    SelectSpec(String),
    ToggleShowAll,
    Exit,
}

impl std::fmt::Display for Level1Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Level1Choice::SelectSpec(id) => write!(f, "SelectSpec({id})"),
            Level1Choice::ToggleShowAll => write!(f, "Show Verified / Archived Specifications"),
            Level1Choice::Exit => write!(f, "Exit"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpecSummary {
    pub id: String,
    pub title: String,
    pub status: SpecificationStatus,
    pub blueprint_count: usize,
    pub task_counts: TaskCounts,
}

impl SpecSummary {
    pub fn from_entry(entry: &SpecificationEntry) -> Self {
        let mut task_counts = TaskCounts::default();
        let mut blueprint_count = 0;

        for bp in &entry.blueprints {
            blueprint_count += 1;
            for task in &bp.tasks {
                task_counts.total += 1;
                let status = match (task.computed_status, task.status) {
                    (TaskStatus::Pending, s) if s != TaskStatus::Pending => s,
                    (c, _) => c,
                };

                match status {
                    TaskStatus::Completed | TaskStatus::Deprecated => {
                        task_counts.completed += 1;
                    }
                    TaskStatus::Ready => {
                        task_counts.ready += 1;
                    }
                    TaskStatus::InProgress => {
                        task_counts.in_progress += 1;
                    }
                    TaskStatus::Pending => {
                        task_counts.pending += 1;
                    }
                    _ => {
                        task_counts.other_active += 1;
                    }
                }
            }
        }

        let status = if entry.computed_status != SpecificationStatus::default() {
            entry.computed_status
        } else {
            entry.compute_status()
        };

        Self {
            id: entry.id.clone(),
            title: entry.title.clone(),
            status,
            blueprint_count,
            task_counts,
        }
    }

    #[must_use]
    pub fn total(&self) -> usize {
        self.task_counts.total
    }

    #[must_use]
    pub fn completed(&self) -> usize {
        self.task_counts.completed
    }

    #[must_use]
    pub fn ready(&self) -> usize {
        self.task_counts.ready
    }

    #[must_use]
    pub fn in_progress(&self) -> usize {
        self.task_counts.in_progress
    }

    #[must_use]
    pub fn pending(&self) -> usize {
        self.task_counts.pending
    }

    #[must_use]
    pub fn other_active(&self) -> usize {
        self.task_counts.other_active
    }
}

#[must_use]
pub fn is_active_specification_status(status: SpecificationStatus) -> bool {
    matches!(
        status,
        SpecificationStatus::Implementation
            | SpecificationStatus::Approved
            | SpecificationStatus::Draft
            | SpecificationStatus::Proposed
    )
}

pub fn build_level1_catalog(manifest: &Manifest, show_all: bool) -> Vec<Level1Choice> {
    let schedule = manifest.production_schedule.clone().unwrap_or_default();

    let mut specs: Vec<&SpecificationEntry> = manifest
        .specifications
        .iter()
        .filter(|s| {
            let status = if s.computed_status != SpecificationStatus::default() {
                s.computed_status
            } else {
                s.compute_status()
            };
            show_all || is_active_specification_status(status)
        })
        .collect();

    specs.sort_by(|a, b| {
        let pos_a = schedule
            .iter()
            .position(|s| s == &a.id)
            .unwrap_or(usize::MAX);
        let pos_b = schedule
            .iter()
            .position(|s| s == &b.id)
            .unwrap_or(usize::MAX);

        let status_a = if a.computed_status != SpecificationStatus::default() {
            a.computed_status
        } else {
            a.compute_status()
        };
        let status_b = if b.computed_status != SpecificationStatus::default() {
            b.computed_status
        } else {
            b.compute_status()
        };

        let active_a = is_active_specification_status(status_a);
        let active_b = is_active_specification_status(status_b);

        if pos_a != pos_b {
            pos_a.cmp(&pos_b)
        } else if active_a != active_b {
            active_b.cmp(&active_a)
        } else {
            a.id.cmp(&b.id)
        }
    });

    let mut choices: Vec<Level1Choice> = specs
        .into_iter()
        .map(|s| Level1Choice::SelectSpec(s.id.clone()))
        .collect();

    choices.push(Level1Choice::ToggleShowAll);
    choices.push(Level1Choice::Exit);

    choices
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::pure::task_machine::TaskStatus;
    use forge_core::registry::{BlueprintEntry, manifest::TaskEntry};

    mod when_building_level1_catalog {
        use super::*;

        #[test]
        fn should_order_active_specs_by_schedule_and_id_with_toggle_and_exit() {
            let s22 = SpecificationEntry {
                id: "S0022".to_string(),
                title: "Stateless MCP 2.0".to_string(),
                blueprints: vec![BlueprintEntry {
                    id: "B001".to_string(),
                    tasks: vec![TaskEntry {
                        id: "T01".to_string(),
                        computed_status: TaskStatus::Ready,
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            };

            let s04 = SpecificationEntry {
                id: "S0004".to_string(),
                title: "Agent Orchestration".to_string(),
                blueprints: vec![BlueprintEntry {
                    id: "B001".to_string(),
                    tasks: vec![TaskEntry {
                        id: "T01".to_string(),
                        computed_status: TaskStatus::Ready,
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            };

            let s25 = SpecificationEntry {
                id: "S0025".to_string(),
                title: "Interactive Explorer".to_string(),
                blueprints: vec![BlueprintEntry {
                    id: "B001".to_string(),
                    tasks: vec![TaskEntry {
                        id: "T01".to_string(),
                        computed_status: TaskStatus::Ready,
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            };

            let s01 = SpecificationEntry {
                id: "S0001".to_string(),
                title: "Facility Foundation".to_string(),
                blueprints: vec![BlueprintEntry {
                    id: "B001".to_string(),
                    tasks: vec![TaskEntry {
                        id: "T01".to_string(),
                        computed_status: TaskStatus::Completed,
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            };

            let manifest = Manifest {
                production_schedule: Some(vec!["S0022".to_string(), "S0004".to_string()]),
                specifications: vec![s01, s25, s04, s22],
                ..Default::default()
            };

            let items = build_level1_catalog(&manifest, false);

            assert_eq!(
                items,
                vec![
                    Level1Choice::SelectSpec("S0022".to_string()),
                    Level1Choice::SelectSpec("S0004".to_string()),
                    Level1Choice::SelectSpec("S0025".to_string()),
                    Level1Choice::ToggleShowAll,
                    Level1Choice::Exit,
                ]
            );

            // With show_all = true, verified specs are also included
            let all_items = build_level1_catalog(&manifest, true);
            assert_eq!(
                all_items,
                vec![
                    Level1Choice::SelectSpec("S0022".to_string()),
                    Level1Choice::SelectSpec("S0004".to_string()),
                    Level1Choice::SelectSpec("S0025".to_string()),
                    Level1Choice::SelectSpec("S0001".to_string()),
                    Level1Choice::ToggleShowAll,
                    Level1Choice::Exit,
                ]
            );
        }
    }

    mod when_computing_spec_summary {
        use super::*;

        #[test]
        fn should_compute_task_counts_and_blueprint_count_correctly() {
            let spec = SpecificationEntry {
                id: "S0004".to_string(),
                title: "Agent Orchestration".to_string(),
                blueprints: vec![
                    BlueprintEntry {
                        id: "B001".to_string(),
                        tasks: vec![
                            TaskEntry {
                                id: "T01".to_string(),
                                computed_status: TaskStatus::Completed,
                                ..Default::default()
                            },
                            TaskEntry {
                                id: "T02".to_string(),
                                computed_status: TaskStatus::Deprecated,
                                ..Default::default()
                            },
                            TaskEntry {
                                id: "T03".to_string(),
                                computed_status: TaskStatus::Ready,
                                ..Default::default()
                            },
                            TaskEntry {
                                id: "T04".to_string(),
                                computed_status: TaskStatus::Ready,
                                ..Default::default()
                            },
                        ],
                        ..Default::default()
                    },
                    BlueprintEntry {
                        id: "B002".to_string(),
                        tasks: vec![
                            TaskEntry {
                                id: "T05".to_string(),
                                computed_status: TaskStatus::InProgress,
                                ..Default::default()
                            },
                            TaskEntry {
                                id: "T06".to_string(),
                                computed_status: TaskStatus::Pending,
                                ..Default::default()
                            },
                            TaskEntry {
                                id: "T07".to_string(),
                                computed_status: TaskStatus::Pending,
                                ..Default::default()
                            },
                            TaskEntry {
                                id: "T08".to_string(),
                                computed_status: TaskStatus::Pending,
                                ..Default::default()
                            },
                        ],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            };

            let summary = SpecSummary::from_entry(&spec);

            assert_eq!(summary.task_counts.total, 8);
            assert_eq!(summary.task_counts.completed, 2);
            assert_eq!(summary.task_counts.ready, 2);
            assert_eq!(summary.task_counts.in_progress, 1);
            assert_eq!(summary.task_counts.pending, 3);
            assert_eq!(summary.task_counts.other_active, 0);
            assert_eq!(summary.blueprint_count, 2);
            assert_eq!(summary.total(), 8);
            assert_eq!(summary.completed(), 2);
            assert_eq!(summary.ready(), 2);
            assert_eq!(summary.in_progress(), 1);
            assert_eq!(summary.pending(), 3);
        }
    }
}

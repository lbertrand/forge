use crate::registry::task::types::Task;
use anyhow::Result;
use std::path::Path;

impl Task {
    pub fn from_markdown(content: &str) -> Result<Self> {
        let mut task = Task::default();
        let mut current_section = "";

        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            if let Some(metadata) = trimmed.strip_prefix("<!-- FORGE_METADATA:") {
                if let Some(end_pos) = metadata.find("-->") {
                    let json_str = metadata[..end_pos].trim();
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str) {
                        // Apply migrations
                        let engine = crate::pure::migration::get_migration_engine();
                        let migrated_val = engine.migrate(val)?;

                        if let Some(obj) = migrated_val.as_object() {
                            for (k, v) in obj {
                                match k.as_str() {
                                    "id" => task.id = v.as_str().unwrap_or("").to_string(),
                                    "blueprint" => {
                                        task.blueprint = v.as_str().unwrap_or("").to_string();
                                    }
                                    "specification" => {
                                        task.specification = v.as_str().unwrap_or("").to_string();
                                    }
                                    "schema_version" => {
                                        task.schema_version = v
                                            .as_u64()
                                            .and_then(|x| u32::try_from(x).ok())
                                            .unwrap_or(0);
                                    }
                                    "depends_on" => {
                                        task.depends_on = v
                                            .as_array()
                                            .map(|a| {
                                                a.iter()
                                                    .filter_map(|x| {
                                                        x.as_str()
                                                            .map(std::string::ToString::to_string)
                                                    })
                                                    .collect()
                                            })
                                            .unwrap_or_default();
                                    }
                                    "blocks" => {
                                        task.blocks = v
                                            .as_array()
                                            .map(|a| {
                                                a.iter()
                                                    .filter_map(|x| {
                                                        x.as_str()
                                                            .map(std::string::ToString::to_string)
                                                    })
                                                    .collect()
                                            })
                                            .unwrap_or_default();
                                    }
                                    _ => {
                                        task.extra.insert(k.clone(), v.clone());
                                    }
                                }
                            }
                        }
                    }
                }
                continue;
            }

            if let Some(header) = trimmed.strip_prefix("# ") {
                if let Some(pos) = header.find(':') {
                    task.id = header[..pos].trim().to_string();
                    task.title = header[pos + 1..].trim().to_string();
                } else {
                    task.title = header.trim().to_string();
                }
            } else if let Some(stripped) = trimmed.strip_prefix("## ") {
                let section = stripped.to_lowercase();
                if section.contains("ears requirements") {
                    current_section = "ears";
                } else if section.contains("bdd scenarios") {
                    current_section = "bdd";
                } else {
                    current_section = "";
                }
            } else if let Some(stripped) = trimmed.strip_prefix("- ") {
                let item = stripped.to_string();
                match current_section {
                    "ears" => task.ears_requirements.push(item),
                    "bdd" => task.bdd_scenarios.push(item),
                    _ => {}
                }
            }
        }

        Ok(task)
    }

    #[must_use]
    pub fn to_markdown(&self) -> String {
        let mut md = format!("# {}: {}\n", self.id, self.title);

        // Metadata block (T09)
        let mut metadata = self.extra.clone();
        if !self.depends_on.is_empty() {
            metadata.insert(
                "depends_on".to_string(),
                serde_json::to_value(&self.depends_on).unwrap(),
            );
        }
        if !self.blocks.is_empty() {
            metadata.insert(
                "blocks".to_string(),
                serde_json::to_value(&self.blocks).unwrap(),
            );
        }
        if !self.specification.is_empty() {
            metadata.insert(
                "specification".to_string(),
                serde_json::to_value(&self.specification).unwrap(),
            );
        }
        if !self.blueprint.is_empty() {
            metadata.insert(
                "blueprint".to_string(),
                serde_json::to_value(&self.blueprint).unwrap(),
            );
        }
        if self.schema_version > 0 {
            metadata.insert(
                "schema_version".to_string(),
                serde_json::to_value(self.schema_version).unwrap(),
            );
        }

        if !metadata.is_empty() {
            md.push_str(&format!(
                "\n<!-- FORGE_METADATA: {} -->\n",
                serde_json::to_string(&metadata).unwrap()
            ));
        }

        md.push_str("\n## 1. EARS REQUIREMENTS\n");
        for req in &self.ears_requirements {
            md.push_str(&format!("- {req}\n"));
        }

        md.push_str("\n## 2. BDD SCENARIOS\n");
        for scenario in &self.bdd_scenarios {
            md.push_str(&format!("- {scenario}\n"));
        }

        md
    }
}

/// Infers a task's specification/blueprint/id from its file path when the
/// Markdown metadata block doesn't already carry them, based on the standard
/// `.../specifications/<S>/blueprints/<B>/tasks/<T>.md` hierarchy. Pure path-string
/// parsing — performs no filesystem access.
pub fn infer_task_identifiers(task: &mut Task, path: &Path) {
    let mut current = path;
    let mut t_id = String::new();
    let mut b_id = String::new();
    let mut s_id = String::new();

    // Path: .../specifications/<S>/blueprints/<B>/tasks/<T>.md
    let mut in_standard_hierarchy = false;
    while let Some(parent) = current.parent() {
        if parent.ends_with("tasks") {
            in_standard_hierarchy = true;
        } else if let Some(grandparent) = parent.parent() {
            if grandparent.ends_with("blueprints") {
                // parent is <B>/
                if b_id.is_empty() {
                    b_id = parent
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_string();
                }
            } else if let Some(greatgrandparent) = grandparent.parent()
                && greatgrandparent.ends_with("specifications")
            {
                // grandparent is <S>/
                if s_id.is_empty() {
                    s_id = grandparent
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_string();
                }
            }
        }
        current = parent;
    }

    if in_standard_hierarchy && let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
        t_id = stem.to_string();
    }

    if task.specification.is_empty() {
        task.specification = s_id;
    }
    if task.blueprint.is_empty() {
        task.blueprint = b_id;
    }
    if task.id.is_empty() {
        task.id = t_id;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod when_parsing_markdown {
        use super::*;

        #[test]
        fn should_parse_id_title_ears_and_bdd_sections() {
            let content = "# T01: Do the thing\n\n## 1. EARS REQUIREMENTS\n- Ubiquitous: The system shall do the thing.\n\n## 2. BDD SCENARIOS\n- GIVEN a thing WHEN done THEN it works.\n";
            let task = Task::from_markdown(content).unwrap();
            assert_eq!(task.id, "T01");
            assert_eq!(task.title, "Do the thing");
            assert_eq!(
                task.ears_requirements,
                vec!["Ubiquitous: The system shall do the thing."]
            );
            assert_eq!(
                task.bdd_scenarios,
                vec!["GIVEN a thing WHEN done THEN it works."]
            );
        }

        #[test]
        fn should_parse_metadata_block_including_depends_on_and_blocks() {
            let content = "# T02: Title\n\n<!-- FORGE_METADATA: {\"depends_on\":[\"T01\"],\"blocks\":[\"T03\"]} -->\n";
            let task = Task::from_markdown(content).unwrap();
            assert_eq!(task.depends_on, vec!["T01".to_string()]);
            assert_eq!(task.blocks, vec!["T03".to_string()]);
        }

        #[test]
        fn should_treat_a_title_only_header_with_no_colon_as_the_title() {
            let content = "# Just A Title\n";
            let task = Task::from_markdown(content).unwrap();
            assert_eq!(task.id, "");
            assert_eq!(task.title, "Just A Title");
        }
    }

    mod when_serializing_to_markdown {
        use super::*;

        #[test]
        fn should_roundtrip_ears_and_bdd_sections() {
            let mut task = Task {
                id: "T01".to_string(),
                title: "Do the thing".to_string(),
                ..Default::default()
            };
            task.ears_requirements
                .push("Ubiquitous: The system shall do the thing.".to_string());
            task.bdd_scenarios
                .push("GIVEN a thing WHEN done THEN it works.".to_string());

            let md = task.to_markdown();
            let reparsed = Task::from_markdown(&md).unwrap();
            assert_eq!(reparsed.id, task.id);
            assert_eq!(reparsed.title, task.title);
            assert_eq!(reparsed.ears_requirements, task.ears_requirements);
            assert_eq!(reparsed.bdd_scenarios, task.bdd_scenarios);
        }

        #[test]
        fn should_include_metadata_block_when_dependencies_are_present() {
            let task = Task {
                id: "T02".to_string(),
                title: "Title".to_string(),
                depends_on: vec!["T01".to_string()],
                ..Default::default()
            };
            let md = task.to_markdown();
            assert!(md.contains("FORGE_METADATA"));
            assert!(md.contains("T01"));
        }

        #[test]
        fn should_omit_metadata_block_when_nothing_to_persist() {
            let task = Task {
                id: "T03".to_string(),
                title: "Title".to_string(),
                schema_version: 0,
                ..Default::default()
            };
            let md = task.to_markdown();
            assert!(!md.contains("FORGE_METADATA"));
        }
    }

    mod when_inferring_task_identifiers {
        use super::*;

        #[test]
        fn should_infer_specification_blueprint_and_task_id_from_standard_path() {
            let mut task = Task::default();
            let path =
                Path::new("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
            infer_task_identifiers(&mut task, path);
            assert_eq!(task.specification, "S0001");
            assert_eq!(task.blueprint, "B001");
            assert_eq!(task.id, "T01");
        }

        #[test]
        fn should_not_override_identifiers_already_present() {
            let mut task = Task {
                specification: "S9999".to_string(),
                ..Default::default()
            };
            let path =
                Path::new("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
            infer_task_identifiers(&mut task, path);
            assert_eq!(task.specification, "S9999");
            assert_eq!(task.blueprint, "B001");
        }

        #[test]
        fn should_leave_identifiers_empty_for_a_non_standard_path() {
            let mut task = Task::default();
            let path = Path::new("some/random/file.md");
            infer_task_identifiers(&mut task, path);
            assert_eq!(task.id, "");
            assert_eq!(task.specification, "");
            assert_eq!(task.blueprint, "");
        }
    }
}

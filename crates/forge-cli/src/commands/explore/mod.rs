pub mod model;
pub mod render;

use anyhow::{Result, anyhow};
use forge_core::pure::task_machine::SpecificationStatus;
use std::path::PathBuf;

pub trait ExplorerPrompter {
    fn select(&mut self, prompt: &str, items: &[String], default: usize) -> Result<Option<usize>>;
}

pub struct DialoguerPrompter;

impl DialoguerPrompter {
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl Default for DialoguerPrompter {
    fn default() -> Self {
        Self::new()
    }
}

impl ExplorerPrompter for DialoguerPrompter {
    fn select(&mut self, prompt: &str, items: &[String], default: usize) -> Result<Option<usize>> {
        let selection = dialoguer::Select::with_theme(&dialoguer::theme::ColorfulTheme::default())
            .with_prompt(prompt)
            .items(items)
            .default(default)
            .interact_opt()?;
        Ok(selection)
    }
}

#[derive(Debug, Clone, Default)]
pub struct ScriptedPrompter {
    responses: std::collections::VecDeque<Option<usize>>,
}

impl ScriptedPrompter {
    #[must_use]
    pub fn new(responses: impl IntoIterator<Item = Option<usize>>) -> Self {
        Self {
            responses: responses.into_iter().collect(),
        }
    }

    pub fn push(&mut self, response: Option<usize>) {
        self.responses.push_back(response);
    }
}

impl ExplorerPrompter for ScriptedPrompter {
    fn select(
        &mut self,
        _prompt: &str,
        _items: &[String],
        _default: usize,
    ) -> Result<Option<usize>> {
        Ok(self.responses.pop_front().unwrap_or(None))
    }
}

pub async fn run(cwd: PathBuf, specification_id: Option<String>, show_all: bool) -> Result<()> {
    run_with_writer(cwd, specification_id, show_all, &mut std::io::stdout()).await
}

pub async fn run_with_writer<W: std::io::Write + Send + 'static>(
    cwd: PathBuf,
    specification_id: Option<String>,
    show_all: bool,
    writer: &mut W,
) -> Result<()> {
    run_with_writer_and_prompter(
        cwd,
        specification_id,
        show_all,
        writer,
        &mut DialoguerPrompter::new(),
    )
}

pub fn run_with_writer_and_prompter<W: std::io::Write, P: ExplorerPrompter>(
    cwd: PathBuf,
    specification_id: Option<String>,
    mut show_all: bool,
    writer: &mut W,
    prompter: &mut P,
) -> Result<()> {
    let root = forge_core::workspace_manager::WorkspaceManager::find_forge_root_from(&cwd)
        .unwrap_or_else(|| cwd.clone());
    let manifest_path = root.join("forge/registry/manifest.json");

    if !manifest_path.exists() {
        return Err(anyhow!(
            "Manifest not found in forge/registry/. Run 'forge init' first."
        ));
    }

    let manifest = forge_core::registry::read_manifest(&manifest_path, None)?;

    if let Some(ref spec_id) = specification_id {
        if !manifest.specifications.iter().any(|s| &s.id == spec_id) {
            return Err(anyhow!("Specification '{spec_id}' not found in manifest"));
        }
        // Direct inspection entry point (T02 Level 2 drill-down target)
        return Ok(());
    }

    if manifest.specifications.is_empty() {
        let header = render::render_level1_header(&manifest, show_all);
        write!(writer, "{header}")?;
        writeln!(writer, "No specifications found in manifest.")?;
        return Ok(());
    }

    loop {
        let choices = model::build_level1_catalog(&manifest, show_all);
        let header = render::render_level1_header(&manifest, show_all);
        write!(writer, "{header}")?;

        let verified_count = manifest
            .specifications
            .iter()
            .filter(|s| {
                let status = if s.computed_status != SpecificationStatus::default() {
                    s.computed_status
                } else {
                    s.compute_status()
                };
                !model::is_active_specification_status(status)
            })
            .count();

        let mut items = Vec::new();
        for choice in &choices {
            match choice {
                model::Level1Choice::SelectSpec(id) => {
                    let entry = manifest.specifications.iter().find(|s| &s.id == id);
                    if let Some(spec) = entry {
                        let summary = model::SpecSummary::from_entry(spec);
                        items.push(render::format_level1_spec_label(&summary));
                    } else {
                        items.push(format!("[{id}]"));
                    }
                }
                model::Level1Choice::ToggleShowAll => {
                    items.push(render::format_level1_toggle_label(verified_count, show_all));
                }
                model::Level1Choice::Exit => {
                    items.push("Exit".to_string());
                }
            }
        }

        let prompt = "Select a specification to explore (Esc/q to exit)";
        let selection = prompter.select(prompt, &items, 0)?;

        match selection {
            None => {
                break;
            }
            Some(index) => {
                if index >= choices.len() {
                    break;
                }
                match &choices[index] {
                    model::Level1Choice::SelectSpec(_id) => {
                        // Level 2 drilldown implemented in T02
                        break;
                    }
                    model::Level1Choice::ToggleShowAll => {
                        show_all = !show_all;
                    }
                    model::Level1Choice::Exit => {
                        break;
                    }
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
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

    #[test]
    fn should_return_error_when_manifest_missing() {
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
        assert!(err.contains("Manifest not found in forge/registry/"));
    }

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
    fn should_toggle_show_all_and_exit_cleanly() {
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

        // Choices at show_all = false:
        // [0]: S0025
        // [1]: ToggleShowAll ("Show Verified / Archived Specifications (1)")
        // [2]: Exit
        //
        // Next iteration at show_all = true:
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
        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Showing: Active Specifications (1 active, 1 verified hidden)"));
        assert!(output.contains("Showing: All Specifications (1 active, 1 verified)"));
    }

    #[test]
    fn should_terminate_cleanly_on_user_cancellation() {
        let temp = tempdir().unwrap();
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "1.0.0".to_string(),
            specifications: vec![],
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
    }
}

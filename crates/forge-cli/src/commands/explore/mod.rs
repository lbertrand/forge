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
    pub recorded_prompts: Vec<String>,
    pub recorded_items: Vec<Vec<String>>,
}

impl ScriptedPrompter {
    #[must_use]
    pub fn new(responses: impl IntoIterator<Item = Option<usize>>) -> Self {
        Self {
            responses: responses.into_iter().collect(),
            recorded_prompts: Vec::new(),
            recorded_items: Vec::new(),
        }
    }

    pub fn push(&mut self, response: Option<usize>) {
        self.responses.push_back(response);
    }
}

impl ExplorerPrompter for ScriptedPrompter {
    fn select(&mut self, prompt: &str, items: &[String], _default: usize) -> Result<Option<usize>> {
        self.recorded_prompts.push(prompt.to_string());
        self.recorded_items.push(items.to_vec());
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
mod tests;

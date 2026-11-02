pub mod model;
pub mod render;

use anyhow::{Result, anyhow};
use forge_core::pure::task_machine::SpecificationStatus;
use std::path::PathBuf;

pub trait ExplorerPrompter {
    fn select(&mut self, prompt: &str, items: &[String], default: usize) -> Result<Option<usize>>;
}

#[derive(Default)]
pub struct DialoguerPrompter;

impl DialoguerPrompter {
    #[must_use]
    pub fn new() -> Self {
        Self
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
}

impl ExplorerPrompter for ScriptedPrompter {
    fn select(&mut self, prompt: &str, items: &[String], _default: usize) -> Result<Option<usize>> {
        self.recorded_prompts.push(prompt.to_string());
        self.recorded_items.push(items.to_vec());
        Ok(self.responses.pop_front().unwrap_or(None))
    }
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
        let spec_entry = manifest
            .specifications
            .iter()
            .find(|spec| &spec.id == spec_id)
            .ok_or_else(|| anyhow!("Specification '{spec_id}' not found in manifest"))?;

        inspect_specification(&root, &manifest, spec_entry, writer, prompter)?;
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
            .filter(|spec| {
                let status = if spec.computed_status != SpecificationStatus::default() {
                    spec.computed_status
                } else {
                    spec.compute_status()
                };
                !model::is_active_specification_status(status)
            })
            .count();

        let mut items = Vec::new();
        for choice in &choices {
            match choice {
                model::Level1Choice::SelectSpec(id) => {
                    let entry = manifest.specifications.iter().find(|spec| &spec.id == id);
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
                    model::Level1Choice::SelectSpec(id) => {
                        let entry = manifest.specifications.iter().find(|spec| &spec.id == id);
                        if let Some(spec) = entry {
                            let outcome =
                                inspect_specification(&root, &manifest, spec, writer, prompter)?;
                            if outcome == Level2Outcome::Exit {
                                break;
                            }
                        }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level2Outcome {
    Back,
    Exit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level3Outcome {
    Back,
    Exit,
}

pub fn inspect_specification<W: std::io::Write, P: ExplorerPrompter>(
    root: &std::path::Path,
    _manifest: &forge_core::registry::Manifest,
    spec_entry: &forge_core::registry::SpecificationEntry,
    writer: &mut W,
    prompter: &mut P,
) -> Result<Level2Outcome> {
    let tree = render::render_specification_tree(spec_entry);
    write!(writer, "{tree}")?;

    loop {
        let choices = model::build_level2_choices(spec_entry);
        let items: Vec<String> = choices
            .iter()
            .map(render::format_level2_choice_label)
            .collect();

        let prompt = "Inspect artifact or navigate";
        let selection = prompter.select(prompt, &items, 0)?;

        match selection {
            None => return Ok(Level2Outcome::Back),
            Some(index) => {
                if index >= choices.len() {
                    return Ok(Level2Outcome::Back);
                }
                match &choices[index] {
                    model::Level2Choice::Inspect(target) => {
                        let outcome = inspect_artifact(root, target, writer, prompter)?;
                        if outcome == Level3Outcome::Exit {
                            return Ok(Level2Outcome::Exit);
                        }
                        write!(writer, "{tree}")?;
                    }
                    model::Level2Choice::Back => return Ok(Level2Outcome::Back),
                    model::Level2Choice::Exit => return Ok(Level2Outcome::Exit),
                }
            }
        }
    }
}

pub fn inspect_artifact<W: std::io::Write, P: ExplorerPrompter>(
    root: &std::path::Path,
    target: &model::ArtifactTarget,
    writer: &mut W,
    prompter: &mut P,
) -> Result<Level3Outcome> {
    let content_res = match target {
        model::ArtifactTarget::Task {
            specification_id,
            blueprint_id,
            task_id,
            ..
        } => forge_core::registry::read_task_definition(
            root,
            specification_id,
            blueprint_id,
            task_id,
        ),
        model::ArtifactTarget::Blueprint {
            specification_id,
            blueprint_id,
            ..
        } => forge_core::registry::read_blueprint(root, specification_id, blueprint_id),
        model::ArtifactTarget::Specification { specification_id } => {
            forge_core::registry::read_specification(root, specification_id, None)
        }
    };

    let rendered = render::render_artifact_view(target, content_res.as_deref().ok());
    write!(writer, "{rendered}")?;

    let items = vec!["<- Back to Specification".to_string(), "Exit".to_string()];
    let prompt = "Navigate";
    let selection = prompter.select(prompt, &items, 0)?;

    match selection {
        Some(1) => Ok(Level3Outcome::Exit),
        Some(0) | None => Ok(Level3Outcome::Back),
        Some(_) => Ok(Level3Outcome::Back),
    }
}

#[cfg(test)]
mod tests;

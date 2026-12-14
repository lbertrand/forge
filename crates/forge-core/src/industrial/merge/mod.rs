pub mod archival;
pub mod dependencies;
pub mod discovery;
pub mod finalization;
pub mod git_integration;

use crate::registry::{self, TaskStatus};
use anyhow::{Result, anyhow};
use dependencies::MergeDependencyService;
use discovery::MergeDiscoveryService;
use finalization::MergeFinalizationService;
use git_integration::MergeGitService;
use std::path::PathBuf;

pub struct IndustrialMergeService {
    cwd: PathBuf,
    discovery: MergeDiscoveryService,
    dependencies: MergeDependencyService,
    git: MergeGitService,
    finalization: MergeFinalizationService,
}

impl IndustrialMergeService {
    pub fn new(cwd: PathBuf) -> Self {
        Self {
            discovery: MergeDiscoveryService::new(cwd.clone()),
            dependencies: MergeDependencyService,
            git: MergeGitService::new(cwd.clone()),
            finalization: MergeFinalizationService::new(cwd.clone()),
            cwd,
        }
    }

    /// Performs the complete, atomic industrial merge for a specific task.
    /// EARS requirements satisfied: Git Merge -> Archival Sweep -> Registry Sync.
    pub fn perform_industrial_merge(&self, global_id: &str) -> Result<()> {
        let manifest_path = self.cwd.join("forge/registry/manifest.json");
        if !manifest_path.exists() {
            anyhow::bail!("Manifest not found in forge/registry/. Run 'forge init' first.");
        }
        let manifest = registry::read_manifest(&manifest_path, Some(global_id))?;
        let all_tasks = self.discovery.collect_all_tasks(&manifest)?;

        let (task, path) = all_tasks
            .get(global_id)
            .ok_or_else(|| anyhow!("Task {global_id} not found in registry"))?
            .clone();

        // 1. Verify all dependencies are COMPLETED or DEPRECATED before proceeding
        self.dependencies
            .verify_dependencies_or_abort(global_id, &all_tasks)?;

        // 2. Perform Git Merge (--no-ff) and resolve manifest conflicts semantically
        let main_branch = self.git.get_main_branch()?;
        self.git
            .perform_git_merge(global_id, &task, &manifest_path)?;

        // 3. Archival Sweep & Finalization
        let retention_days = manifest.config.effective_archive_retention_days();
        self.finalization
            .finalize_merged_task(global_id, &task, &main_branch, retention_days)?;

        // 4. Registry Sync: Transition status to Completed via transition_task
        registry::transition_task(
            &path,
            TaskStatus::Approved,
            TaskStatus::Completed,
            Some(registry::AgentRole::Integrator),
            Some(global_id),
            None,
        )?;

        Ok(())
    }

    /// Integrates all approved tasks, sorting them by dependencies first.
    pub fn perform_industrial_merge_all(&self) -> Result<()> {
        eprintln!("Integration Started (Merging approved tasks)");

        let manifest_path = self.cwd.join("forge/registry/manifest.json");
        if !manifest_path.exists() {
            anyhow::bail!("Manifest not found in forge/registry/. Run 'forge init' first.");
        }
        let manifest = registry::read_manifest(&manifest_path, None)?;

        let mut all_tasks = self.discovery.collect_all_tasks(&manifest)?;

        let mut approved_tasks = Vec::new();
        for (global_id, (task, _)) in &all_tasks {
            if task.status == TaskStatus::Approved {
                approved_tasks.push(global_id.clone());
            }
        }

        if approved_tasks.is_empty() {
            eprintln!("No APPROVED tasks ready for merge.");
            return Ok(());
        }

        let sorted_tasks = self.sort_approved_tasks(&approved_tasks, &all_tasks)?;

        for global_id in sorted_tasks {
            if !self
                .dependencies
                .check_dependencies_completed(&global_id, &all_tasks)?
            {
                continue;
            }

            self.perform_industrial_merge(&global_id)?;
            eprintln!("Task {global_id} integrated successfully.");

            if let Some(entry) = all_tasks.get_mut(&global_id) {
                entry.0.status = TaskStatus::Completed;
            }
        }

        Ok(())
    }

    pub fn sort_approved_tasks(
        &self,
        approved_tasks: &[String],
        all_tasks: &std::collections::HashMap<String, (registry::Task, PathBuf)>,
    ) -> Result<Vec<String>> {
        crate::pure::graph_solver::merge_ordering::sort_approved_tasks(approved_tasks, all_tasks)
    }
}

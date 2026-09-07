use crate::registry::read_manifest;
use anyhow::Result;
use std::path::Path;
use walkdir::WalkDir;

pub struct PurityValidator;

impl PurityValidator {
    pub fn check(project_root: &Path, global_id: Option<&str>) -> Result<()> {
        let manifest_path = project_root.join("forge/registry/manifest.json");
        let manifest = read_manifest(&manifest_path, global_id)?;

        let config = match &manifest.config.purity {
            Some(c) => c,
            None => return Ok(()),
        };

        let effective_root = if let Some(gid) = global_id {
            let ws = project_root.join("forge/_runtime/workspaces").join(gid);
            if ws.exists() {
                ws
            } else {
                project_root.to_path_buf()
            }
        } else {
            project_root.to_path_buf()
        };

        for pure_dir_rel in &config.pure_directories {
            let pure_dir = effective_root.join(pure_dir_rel);
            if !pure_dir.exists() {
                continue;
            }

            for entry in WalkDir::new(pure_dir)
                .into_iter()
                .filter_map(std::result::Result::ok)
            {
                if entry.file_type().is_file() {
                    let path = entry.path();
                    let ext = path
                        .extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or_default();
                    if config
                        .extensions
                        .iter()
                        .any(|e| e.trim_start_matches('.') == ext)
                    {
                        let content = std::fs::read_to_string(path)?;
                        for pattern in &config.forbidden_patterns {
                            if content.contains(pattern) {
                                anyhow::bail!(
                                    "Purity Violation: Forbidden pattern '{}' found in pure module {:?}",
                                    pattern,
                                    path.strip_prefix(&effective_root).unwrap_or(path)
                                );
                            }
                        }
                    }
                }
            }
        }

        Ok(())
    }
}

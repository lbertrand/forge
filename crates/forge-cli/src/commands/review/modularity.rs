use anyhow::Result;
use forge_core::validator::ModularityValidator;
use std::path::Path;

pub fn check_modularity(cwd: &Path) -> Result<()> {
    println!("Running Modularity Compliance Check (SCALPEL)...");
    let mut files_checked = 0;
    // We pragmatically scan crates/ for modularity violations
    let crates_dir = cwd.join("crates");
    if crates_dir.exists() {
        for entry in walkdir::WalkDir::new(&crates_dir)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let path = entry.path();
            if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("rs") {
                ModularityValidator::check_file_health(path)?;
                files_checked += 1;
            }
        }
    }
    println!("Modularity verified across {} files.", files_checked);
    Ok(())
}

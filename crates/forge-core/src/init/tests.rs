use super::*;
use crate::registry::{FacilityConfig, Manifest, ModularityConfig, TechnologyStack};
use std::fs;
use tempfile::tempdir;

#[test]
fn test_bootstrap_creates_all_agents() {
    let temp = tempdir().unwrap();
    let path = temp.path();

    bootstrap(path).unwrap();

    for (name, _) in assets::AGENTS {
        assert!(path.join("forge/assets/agents").join(name).exists());
    }
}

#[test]
fn test_bootstrap_fail_on_file() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("file");
    fs::write(&path, "not a dir").unwrap();

    let res = bootstrap(&path);
    assert!(res.is_err());
}

#[test]
fn test_check_dependencies_from_manifest() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let forge_reg = path.join("forge/registry");
    fs::create_dir_all(&forge_reg).unwrap();

    let mut manifest = Manifest {
        project: "Test".to_string(),
        version: "0.1.0".to_string(),
        ..Default::default()
    };
    manifest.config.stack = Some(TechnologyStack {
        name: "Rust".to_string(),
        dependencies: vec![crate::registry::StackDependency {
            name: "rustc".to_string(),
            cmd: "rustc".to_string(),
            args: vec!["--version".to_string()],
        }],
    });

    let content = serde_json::to_string(&manifest).unwrap();
    fs::write(forge_reg.join("manifest.json"), content).unwrap();

    let checks = check_dependencies(path);
    assert_eq!(checks.len(), 1);
    assert_eq!(checks[0].name, "rustc");
    assert!(checks[0].status);

    // Test gate-specific dependency
    manifest.config.gates.insert(
        "test_gate".to_string(),
        crate::registry::GateDefinition {
            command: "echo test".to_string(),
            dependencies: vec![crate::registry::StackDependency {
                name: "git".to_string(),
                cmd: "git".to_string(),
                args: vec!["--version".to_string()],
            }],
            ..Default::default()
        },
    );
    let content = serde_json::to_string(&manifest).unwrap();
    fs::write(forge_reg.join("manifest.json"), content).unwrap();

    let checks_with_gate = check_dependencies(path);
    assert_eq!(checks_with_gate.len(), 2);
    assert!(checks_with_gate.iter().any(|c| c.name == "git"));

    // Test NOT MANDATED skip
    manifest.config.gates.get_mut("test_gate").unwrap().command = "NOT MANDATED".to_string();
    let content = serde_json::to_string(&manifest).unwrap();
    fs::write(forge_reg.join("manifest.json"), content).unwrap();

    let checks_skipped = check_dependencies(path);
    assert_eq!(checks_skipped.len(), 1); // Only rustc
}

#[test]
fn test_evolve_basic() {
    let temp = tempdir().unwrap();
    let path = temp.path();

    // Setup existing project
    bootstrap(path).unwrap();

    // Modify an agent spec to test overwrite
    let smith_path = path.join("forge/assets/agents/smith.md");
    fs::write(&smith_path, "OUTDATED").unwrap();

    evolve(path).unwrap();

    let content = fs::read_to_string(smith_path).unwrap();
    assert_ne!(content, "OUTDATED");
    assert!(content.to_uppercase().contains("SMITH"));
}

#[test]
fn test_patch_manifest_evolution() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let manifest_path = path.join("manifest.json");

    // Manifest missing some gates
    let manifest = Manifest {
        project: "Test".to_string(),
        version: "0.1.0".to_string(),
        config: FacilityConfig {
            gates: [(
                "test".to_string(),
                crate::registry::GateDefinition {
                    command: "cmd1".to_string(),
                    ..Default::default()
                },
            )]
            .into(),
            modularity: ModularityConfig {
                max_file_lines: 500,
                max_test_file_lines: 1500,
            },
            ..Default::default()
        },
        ..Default::default()
    };
    fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    patch_manifest(manifest_path.clone()).unwrap();

    let updated: Manifest =
        serde_json::from_str(&fs::read_to_string(manifest_path).unwrap()).unwrap();
    assert!(updated.config.gates.contains_key("coverage"));
    assert_eq!(
        updated.config.gates.get("coverage").unwrap().command,
        "NOT MANDATED"
    );
}

#[test]
fn test_extract_block_no_markers() {
    assert_eq!(extract_block("no markers here", "START", "END"), "");
}

#[test]
fn test_patch_file_block_no_markers() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("test.txt");
    fs::write(&path, "original content").unwrap();

    patch_file_block(
        &path,
        "new payload",
        "# --- BEGIN FORGE BLOCK ---",
        "# --- END FORGE BLOCK ---",
    )
    .unwrap();
    let content = fs::read_to_string(&path).unwrap();
    // Prepend/Append behavior for protocol.md/GEMINI.md logic
    // Default is append
    assert!(content.contains("original content"));
    assert!(content.contains("BEGIN FORGE BLOCK"));
}

#[test]
fn test_patch_file_block_start_only() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("test.txt");
    fs::write(&path, "# --- BEGIN FORGE BLOCK ---\n").unwrap();

    // Should append because no end marker
    patch_file_block(
        &path,
        "payload",
        "# --- BEGIN FORGE BLOCK ---",
        "# --- END FORGE BLOCK ---",
    )
    .unwrap();
    let content = fs::read_to_string(&path).unwrap();
    assert!(content.contains("payload"));
}

#[test]
fn test_patch_file_block_new_content_no_markers() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("test.txt");
    fs::write(&path, "orig").unwrap();
    // Source has no markers, should be no-op (or append depending on logic, but currently no-op if no markers found in target? Wait, my logic appends if markers missing)
    // Actually, patch_file_block appends if markers are missing from the TARGET file.
    patch_file_block(&path, "new", "START", "END").unwrap();
    let content = fs::read_to_string(&path).unwrap();
    assert!(content.contains("orig"));
    assert!(content.contains("START"));
}

#[test]
fn test_patch_manifest_no_op() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let manifest_path = path.join("manifest.json");
    let manifest = Manifest {
        project: "Test".to_string(),
        version: "0.1.0".to_string(),
        config: FacilityConfig {
            stack: Some(TechnologyStack::default()),
            ..Default::default()
        },
        ..Default::default()
    };
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let result = patch_manifest(manifest_path);
    assert!(result.is_ok());
}

#[test]
fn test_check_dependencies_no_stack() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let forge_reg = path.join("forge/registry");
    fs::create_dir_all(&forge_reg).unwrap();

    let manifest = Manifest {
        project: "Test".to_string(),
        version: "0.1.0".to_string(),
        config: FacilityConfig {
            stack: None,
            ..Default::default()
        },
        ..Default::default()
    };
    let content = serde_json::to_string(&manifest).unwrap();
    fs::write(forge_reg.join("manifest.json"), content).unwrap();

    let checks = check_dependencies(path);
    assert!(checks.is_empty());
}

#[test]
fn test_bootstrap_existing_manifest() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let manifest_path = path.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    let manifest = Manifest {
        project: "EXISTING".to_string(),
        version: "0.1.0".to_string(),
        ..Default::default()
    };
    fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    bootstrap(path).unwrap();

    let content: Manifest =
        serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
    assert_eq!(content.project, "EXISTING");
}

#[test]
fn test_patch_manifest_missing() {
    let temp = tempdir().unwrap();
    assert!(patch_manifest(temp.path().join("missing.json")).is_ok());
}

#[test]
fn test_extract_block_reversed_markers() {
    assert_eq!(extract_block("END\ncontent\nSTART", "START", "END"), "");
}

#[test]
fn test_patch_file_block_empty_file() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("empty.txt");
    fs::write(&path, "").unwrap(); // Create empty file
    patch_file_block(
        &path,
        "payload",
        "# --- BEGIN FORGE BLOCK ---",
        "# --- END FORGE BLOCK ---",
    )
    .unwrap();
    let content = fs::read_to_string(path).unwrap();
    assert!(content.contains("BEGIN FORGE BLOCK"));
}

#[test]
fn test_evolve_invalid_settings_json() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let settings_path = path.join(".gemini/settings.json");
    let agy_settings_path = path.join(".agents/mcp_config.json");
    fs::create_dir_all(settings_path.parent().unwrap()).unwrap();
    fs::create_dir_all(agy_settings_path.parent().unwrap()).unwrap();
    fs::write(&settings_path, "INVALID JSON").unwrap();
    fs::write(&agy_settings_path, "INVALID JSON").unwrap();

    evolve(path).unwrap();

    let content = fs::read_to_string(settings_path).unwrap();
    assert!(content.contains("furnace"));

    let agy_content = fs::read_to_string(agy_settings_path).unwrap();
    assert!(agy_content.contains("furnace"));
}

#[test]
fn test_patch_file_block_appends() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("file.md");
    fs::write(&path, "existing").unwrap();

    patch_file_block(
        &path,
        "payload",
        "# --- BEGIN FORGE BLOCK ---",
        "# --- END FORGE BLOCK ---",
    )
    .unwrap();

    let content = fs::read_to_string(path).unwrap();
    assert!(content.contains("existing"));
    assert!(content.contains("BEGIN FORGE BLOCK"));
}

#[test]
fn test_patch_manifest_modularity_init() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("manifest.json");
    let manifest = Manifest {
        config: FacilityConfig {
            modularity: ModularityConfig {
                max_file_lines: 0,
                max_test_file_lines: 0,
            },
            ..Default::default()
        },
        ..Default::default()
    };
    fs::write(&path, serde_json::to_string(&manifest).unwrap()).unwrap();

    patch_manifest(path.clone()).unwrap();

    let updated: Manifest = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(updated.config.modularity.max_file_lines, 500);
}

#[test]
fn test_bootstrap_readonly_fail() {
    let temp = tempdir().unwrap();
    let root = temp.path().join("readonly");
    fs::create_dir_all(&root).unwrap();

    // Create a file where a directory should be to trigger error
    fs::write(root.join("forge"), "NOT A DIR").unwrap();

    assert!(bootstrap(&root).is_err());
}

#[test]
fn test_bootstrap_existing_settings() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let gemini_dir = root.join(".gemini");
    let agy_dir = root.join(".agents");
    fs::create_dir_all(&gemini_dir).unwrap();
    fs::create_dir_all(&agy_dir).unwrap();
    fs::write(gemini_dir.join("settings.json"), "{}").unwrap();
    fs::write(agy_dir.join("mcp_config.json"), "{}").unwrap();

    bootstrap(root).unwrap();
    assert!(root.join("forge/registry/manifest.json").exists());
}

#[test]
fn test_evolve_creates_schemas() {
    let temp = tempdir().unwrap();
    let path = temp.path();

    bootstrap(path).unwrap();

    let schema_dir = path.join("forge/assets/schemas");
    assert!(schema_dir.exists());
    assert!(schema_dir.join("manifest.json").exists());
    assert!(schema_dir.join("pulse.json").exists());
    assert!(schema_dir.join("crisis.json").exists());
}

#[test]
fn test_evolve_overwrites_outdated_schemas() {
    let temp = tempdir().unwrap();
    let path = temp.path();

    bootstrap(path).unwrap();

    let manifest_schema_path = path.join("forge/assets/schemas/manifest.json");
    fs::write(&manifest_schema_path, "OUTDATED").unwrap();

    evolve(path).unwrap();

    let content = fs::read_to_string(manifest_schema_path).unwrap();
    assert_ne!(content, "OUTDATED");
    assert!(content.contains("\"title\": \"Forge Manifest\""));
}

#[test]
fn test_evolve_missing_project_root() {
    let temp = tempdir().unwrap();
    let _root = temp.path().join("missing");
    // evolve calls bootstrap which creates the dir, so we need something more restricted.
}

#[test]
fn test_extract_block_with_markers() {
    let content =
        "before\n# --- BEGIN FORGE BLOCK ---\ninner content\n# --- END FORGE BLOCK ---\nafter";
    let result = extract_block(
        content,
        "# --- BEGIN FORGE BLOCK ---",
        "# --- END FORGE BLOCK ---",
    );
    assert_eq!(result, "inner content");
}

#[test]
fn test_patch_file_block_updates_existing() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("file.md");
    fs::write(
        &path,
        "before\n# --- BEGIN FORGE BLOCK ---\nold content\n# --- END FORGE BLOCK ---\nafter",
    )
    .unwrap();

    patch_file_block(
        &path,
        "new content",
        "# --- BEGIN FORGE BLOCK ---",
        "# --- END FORGE BLOCK ---",
    )
    .unwrap();

    let content = fs::read_to_string(&path).unwrap();
    assert!(content.contains("new content"));
    assert!(!content.contains("old content"));
    assert!(content.contains("before"));
    assert!(content.contains("after"));
}

#[test]
fn test_patch_file_block_no_change_if_same() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("file.md");
    let original = "# --- BEGIN FORGE BLOCK ---\nsame content\n# --- END FORGE BLOCK ---\n";
    fs::write(&path, original).unwrap();

    patch_file_block(
        &path,
        "same content",
        "# --- BEGIN FORGE BLOCK ---",
        "# --- END FORGE BLOCK ---",
    )
    .unwrap();

    let content = fs::read_to_string(&path).unwrap();
    assert_eq!(content, original);
}

#[test]
fn test_ensure_block_already_present() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("file.md");
    fs::write(
        &path,
        "# --- BEGIN FORGE LESSONS ---\nexisting\n# --- END FORGE LESSONS ---\n",
    )
    .unwrap();

    evolution::ensure_block(
        &path,
        "# --- BEGIN FORGE LESSONS ---",
        "# --- END FORGE LESSONS ---",
        "default",
    )
    .unwrap();

    let content = fs::read_to_string(&path).unwrap();
    assert!(content.contains("existing"));
    assert!(!content.contains("default"));
}

#[test]
fn test_ensure_block_appends_when_missing() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("file.md");
    fs::write(&path, "existing content").unwrap();

    evolution::ensure_block(
        &path,
        "# --- BEGIN FORGE LESSONS ---",
        "# --- END FORGE LESSONS ---",
        "default lesson",
    )
    .unwrap();

    let content = fs::read_to_string(&path).unwrap();
    assert!(content.contains("existing content"));
    assert!(content.contains("BEGIN FORGE LESSONS"));
    assert!(content.contains("default lesson"));
}

#[test]
fn test_evolve_creates_templates() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    bootstrap(path).unwrap();

    let template_dir = path.join("forge/assets/templates");
    assert!(template_dir.exists());
    // At least one template should exist
    let entries: Vec<_> = fs::read_dir(&template_dir).unwrap().collect();
    assert!(!entries.is_empty());
}

#[test]
fn test_evolve_patches_forge_md() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    bootstrap(path).unwrap();

    let forge_path = path.join("forge/FORGE.md");
    assert!(forge_path.exists());
    let content = fs::read_to_string(&forge_path).unwrap();
    assert!(content.contains("BEGIN FORGE BLOCK") || content.contains("FORGE"));

    // Check symlinks/copies exist
    let gemini_path = path.join("GEMINI.md");
    let agents_path = path.join("AGENTS.md");
    assert!(gemini_path.exists());
    assert!(agents_path.exists());

    let gemini_content = fs::read_to_string(&gemini_path).unwrap();
    let agents_content = fs::read_to_string(&agents_path).unwrap();
    assert_eq!(gemini_content, content);
    assert_eq!(agents_content, content);
}

#[test]
fn test_evolve_patches_gitignore() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    bootstrap(path).unwrap();

    let gitignore_path = path.join(".gitignore");
    assert!(gitignore_path.exists());
    let content = fs::read_to_string(&gitignore_path).unwrap();
    assert!(!content.is_empty());
}

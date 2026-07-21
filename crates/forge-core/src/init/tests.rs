use super::*;
use crate::registry::{FacilityConfig, Manifest, ModularityConfig, TechnologyStack};
use std::fs;
use tempfile::tempdir;

#[cfg(test)]
mod suite {
    use super::*;

    mod when_bootstrapping_forge {
        use super::*;

        #[test]
        fn should_create_all_agent_assets() {
            let temp = tempdir().unwrap();
            let path = temp.path();

            bootstrap(path).unwrap();

            for (name, _) in assets::AGENTS {
                assert!(path.join("forge/assets/agents").join(name).exists());
            }
        }

        #[test]
        fn should_establish_correct_hierarchy_in_blank_directory_on_init() {
            // BDD Scenario: GIVEN a blank directory WHEN forge init (bootstrap) is run THEN the new hierarchy is established correctly.
            let temp = tempdir().unwrap();
            let path = temp.path();

            bootstrap(path).unwrap();

            // Verify registry exists
            assert!(path.join("forge/registry/manifest.json").exists());
            assert!(path.join("forge/registry/specifications").is_dir());

            // Verify core assets exist
            assert!(path.join("forge/assets/protocol.md").exists());
            assert!(path.join("forge/assets/facility.md").exists());
            assert!(path.join(".gitignore").exists());

            // Verify agents assets exist
            for (name, _) in assets::AGENTS {
                assert!(path.join("forge/assets/agents").join(name).exists());
            }

            // Verify templates exist
            for (name, _) in assets::TEMPLATES {
                assert!(path.join(name).exists());
            }

            // Verify schemas exist
            for (name, _) in assets::SCHEMAS {
                assert!(path.join("forge/assets/schemas").join(name).exists());
            }

            // Verify AGENTS.md symlink in .agents/
            let agents_link = path.join(".agents/AGENTS.md");
            assert!(agents_link.exists());
            let meta = std::fs::symlink_metadata(&agents_link).unwrap();
            assert!(meta.file_type().is_symlink());
            let target = std::fs::read_link(&agents_link).unwrap();
            assert_eq!(target.to_str().unwrap(), "../forge/assets/facility.md");

            // Verify mcp config
            assert!(path.join(".agents/mcp_config.json").exists());
        }

        #[test]
        fn should_not_contain_redundant_philosophy_blocks_in_agents() {
            // GIVEN a refactored persona WHEN read THEN it contains no "CORE ENGINEERING PHILOSOPHY" block
            for (name, content) in assets::AGENTS {
                assert!(
                    !content.contains("CORE ENGINEERING PHILOSOPHY"),
                    "Agent persona {} contains redundant CORE ENGINEERING PHILOSOPHY block",
                    name
                );
            }
        }

        #[test]
        fn should_fail_when_target_path_is_a_file_instead_of_directory() {
            let temp = tempdir().unwrap();
            let path = temp.path().join("file");
            fs::write(&path, "not a dir").unwrap();

            let res = bootstrap(&path);
            assert!(res.is_err());
        }

        #[test]
        fn should_preserve_existing_manifest() {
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
        fn should_fail_when_bootstrap_directory_is_readonly() {
            let temp = tempdir().unwrap();
            let root = temp.path().join("readonly");
            fs::create_dir_all(&root).unwrap();

            // Create a file where a directory should be to trigger error
            fs::write(root.join("forge"), "NOT A DIR").unwrap();

            assert!(bootstrap(&root).is_err());
        }

        #[test]
        fn should_initialize_with_existing_settings_present() {
            let temp = tempdir().unwrap();
            let root = temp.path();
            let agy_dir = root.join(".agents");
            fs::create_dir_all(&agy_dir).unwrap();
            fs::write(agy_dir.join("mcp_config.json"), "{}").unwrap();

            bootstrap(root).unwrap();
            assert!(root.join("forge/registry/manifest.json").exists());
        }
    }

    mod when_checking_manifest_dependencies {
        use super::*;

        #[test]
        fn should_validate_dependencies_specified_in_manifest() {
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
            manifest.config.gates.get_mut("test_gate").unwrap().command =
                "NOT MANDATED".to_string();
            let content = serde_json::to_string(&manifest).unwrap();
            fs::write(forge_reg.join("manifest.json"), content).unwrap();

            let checks_skipped = check_dependencies(path);
            assert_eq!(checks_skipped.len(), 1); // Only rustc
        }

        #[test]
        fn should_skip_validation_when_no_technology_stack_is_defined() {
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
    }

    mod when_evolving_forge {
        use super::*;

        #[test]
        fn should_overwrite_outdated_agent_assets_with_defaults() {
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
        fn should_handle_invalid_settings_json_gracefully() {
            let temp = tempdir().unwrap();
            let path = temp.path();
            let agy_settings_path = path.join(".agents/mcp_config.json");
            fs::create_dir_all(agy_settings_path.parent().unwrap()).unwrap();
            fs::write(&agy_settings_path, "INVALID JSON").unwrap();

            evolve(path).unwrap();

            let agy_content = fs::read_to_string(agy_settings_path).unwrap();
            assert!(agy_content.contains("furnace"));
        }

        #[test]
        fn should_migrate_legacy_files_on_evolve() {
            let temp = tempdir().unwrap();
            let path = temp.path();

            // Setup legacy files
            let legacy_forge_md = path.join("forge/FORGE.md");
            let legacy_protocol_md = path.join("forge/protocol.md");
            fs::create_dir_all(legacy_forge_md.parent().unwrap()).unwrap();
            fs::write(&legacy_forge_md, "legacy forge content").unwrap();
            fs::write(&legacy_protocol_md, "legacy protocol content").unwrap();

            evolve(path).unwrap();

            // Check that they were migrated and root files were removed/replaced
            assert!(!legacy_forge_md.exists());
            assert!(!legacy_protocol_md.exists());
            assert!(path.join("forge/assets/facility.md").exists());
            assert!(path.join("forge/assets/protocol.md").exists());

            // .agents/AGENTS.md should exist
            let agents_path = path.join(".agents/AGENTS.md");
            assert!(agents_path.exists());

            // Assert it is a symlink pointing to the correct location
            let meta = std::fs::symlink_metadata(&agents_path).unwrap();
            assert!(meta.file_type().is_symlink());
            let target = std::fs::read_link(&agents_path).unwrap();
            assert_eq!(target.to_str().unwrap(), "../forge/assets/facility.md");
        }

        #[test]
        fn should_fallback_to_copying_content_on_symlink_failure() {
            // BDD Scenario: [Symlink Failure Fallback]
            let temp = tempdir().unwrap();
            let path = temp.path();

            evolution::SYMLINK_FAIL.with(|fail_cell| fail_cell.set(true));

            let legacy_forge_md = path.join("forge/FORGE.md");
            fs::create_dir_all(legacy_forge_md.parent().unwrap()).unwrap();
            fs::write(&legacy_forge_md, "legacy forge content").unwrap();

            let evolve_res = evolve(path);
            evolution::SYMLINK_FAIL.with(|fail_cell| fail_cell.set(false));
            evolve_res.unwrap();

            let agents_path = path.join(".agents/AGENTS.md");
            assert!(agents_path.exists());

            let meta = std::fs::symlink_metadata(&agents_path).unwrap();
            assert!(!meta.file_type().is_symlink());

            let copied_content = fs::read_to_string(&agents_path).unwrap();
            let original_content =
                fs::read_to_string(path.join("forge/assets/facility.md")).unwrap();
            assert_eq!(copied_content, original_content);
        }

        #[test]
        fn should_create_schema_assets() {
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
        fn should_overwrite_outdated_schema_assets() {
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
        fn should_create_template_assets() {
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
        fn should_patch_forge_readme_and_distribute_copies() {
            let temp = tempdir().unwrap();
            let path = temp.path();
            bootstrap(path).unwrap();

            let forge_path = path.join("forge/assets/facility.md");
            assert!(forge_path.exists());
            let content = fs::read_to_string(&forge_path).unwrap();
            assert!(content.contains("BEGIN FORGE BLOCK") || content.contains("FORGE"));

            // Check symlinks/copies exist
            let gemini_path = path.join("GEMINI.md");
            let agents_path = path.join(".agents/AGENTS.md");
            assert!(!gemini_path.exists());
            assert!(agents_path.exists());

            let agents_content = fs::read_to_string(&agents_path).unwrap();
            assert_eq!(agents_content, content);
        }

        #[test]
        fn should_patch_gitignore_correctly() {
            let temp = tempdir().unwrap();
            let path = temp.path();
            bootstrap(path).unwrap();

            let gitignore_path = path.join(".gitignore");
            assert!(gitignore_path.exists());
            let content = fs::read_to_string(&gitignore_path).unwrap();
            assert!(!content.is_empty());
        }
    }

    mod when_patching_manifest {
        use super::*;

        #[test]
        fn should_evolve_manifest_by_adding_missing_gate_definitions() {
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
        fn should_be_a_no_op_when_manifest_is_already_up_to_date() {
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
        fn should_be_a_no_op_when_manifest_file_is_missing() {
            let temp = tempdir().unwrap();
            assert!(patch_manifest(temp.path().join("missing.json")).is_ok());
        }

        #[test]
        fn should_initialize_default_modularity_thresholds_if_unset() {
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

            let updated: Manifest =
                serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
            assert_eq!(updated.config.modularity.max_file_lines, 500);
        }
    }

    mod when_manipulating_marked_text_blocks {
        use super::*;

        #[test]
        fn should_extract_empty_string_when_no_markers_are_present() {
            assert_eq!(extract_block("no markers here", "START", "END"), "");
        }

        #[test]
        fn should_extract_empty_string_when_markers_are_reversed() {
            assert_eq!(extract_block("END\ncontent\nSTART", "START", "END"), "");
        }

        #[test]
        fn should_extract_inner_content_when_valid_markers_exist() {
            let content = "before\n# --- BEGIN FORGE BLOCK ---\ninner content\n# --- END FORGE BLOCK ---\nafter";
            let result = extract_block(
                content,
                "# --- BEGIN FORGE BLOCK ---",
                "# --- END FORGE BLOCK ---",
            );
            assert_eq!(result, "inner content");
        }

        #[test]
        fn should_append_payload_if_no_markers_are_found_in_target_file() {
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
            assert!(content.contains("original content"));
            assert!(content.contains("BEGIN FORGE BLOCK"));
        }

        #[test]
        fn should_append_payload_if_only_start_marker_is_found() {
            let temp = tempdir().unwrap();
            let path = temp.path().join("test.txt");
            fs::write(&path, "# --- BEGIN FORGE BLOCK ---\n").unwrap();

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
        fn should_append_payload_even_if_target_file_is_empty() {
            let temp = tempdir().unwrap();
            let path = temp.path().join("empty.txt");
            fs::write(&path, "").unwrap();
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
        fn should_replace_existing_content_within_markers() {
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
        fn should_make_no_changes_if_content_within_markers_is_identical() {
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
        fn should_ensure_block_already_present() {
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
        fn should_ensure_block_appends_when_missing() {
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
    }
}

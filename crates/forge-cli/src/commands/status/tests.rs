use super::dashboard::*;
use super::detail::*;
use super::ui::*;
use forge_core::pure::task_machine::{PulsePhase, TaskStatus};
use forge_core::registry::manifest::TaskEntry;
use forge_core::registry::{BlueprintEntry, Manifest, SpecificationEntry};
use std::fs;
use tempfile::tempdir;

mod when_retrieving_dashboard_data {
    use super::*;

    #[test]
    fn should_extract_basic_dashboard_data_correctly() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        let manifest = Manifest {
            project: "Test".to_string(),
            version: "1".to_string(),
            production_schedule: Some(vec!["S2".to_string()]),
            specifications: vec![
                SpecificationEntry {
                    id: "S1".to_string(),
                    title: "S1".to_string(),
                    blueprints: vec![BlueprintEntry {
                        id: "B1".to_string(),
                        title: "B1".to_string(),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S2".to_string(),
                    title: "S2".to_string(),
                    blueprints: vec![BlueprintEntry {
                        id: "B2".to_string(),
                        title: "B2".to_string(),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S3".to_string(),
                    title: "Strategic".to_string(),
                    blueprints: vec![],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let data = get_dashboard_data(path, &manifest).unwrap();

        assert_eq!(data.production_focus.unwrap().id, "S2");
        assert_eq!(data.backlog.len(), 1);
        assert_eq!(data.backlog[0].id, "S1");
        assert_eq!(data.strategic.len(), 1);
    }

    #[test]
    fn should_extract_complex_dashboard_data_correctly() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        let manifest = Manifest {
            production_schedule: Some(vec!["S1".to_string()]),
            specifications: vec![
                SpecificationEntry {
                    id: "S1".to_string(),
                    title: "S1".to_string(),
                    blueprints: vec![BlueprintEntry {
                        id: "B1".to_string(),
                        tasks: vec![TaskEntry {
                            id: "T1".to_string(),
                            computed_status: TaskStatus::InProgress,
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S2".to_string(),
                    title: "S2".to_string(),
                    blueprints: vec![BlueprintEntry {
                        id: "B2".to_string(),
                        tasks: vec![TaskEntry {
                            id: "T2".to_string(),
                            computed_status: TaskStatus::Pending,
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S3".to_string(),
                    title: "S3".to_string(),
                    blueprints: vec![BlueprintEntry {
                        id: "B3".to_string(),
                        tasks: vec![TaskEntry {
                            id: "T3".to_string(),
                            computed_status: TaskStatus::Completed,
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S4".to_string(),
                    title: "S4".to_string(),
                    blueprints: vec![BlueprintEntry {
                        id: "B4".to_string(),
                        tasks: vec![TaskEntry {
                            id: "T4".to_string(),
                            computed_status: TaskStatus::Completed,
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let data = get_dashboard_data(path, &manifest).unwrap();

        assert_eq!(data.production_focus.unwrap().id, "S1");
        assert_eq!(data.backlog.len(), 1);
        assert_eq!(data.backlog[0].id, "S2");
        assert_eq!(data.completed.len(), 2);
        assert!(data.completed.iter().any(|s| s.id == "S3"));
        assert!(data.completed.iter().any(|s| s.id == "S4"));
    }

    #[test]
    fn should_load_cached_status_from_disk_and_evaluate_staleness() {
        use forge_core::pure::model_resolution::{
            ModelQuotaInfo, PersonaMatrix, PersonaModelConfig, QuotaCache,
        };

        let temp = tempdir().unwrap();
        let runtime_dir = temp.path().join("forge/_runtime");
        fs::create_dir_all(&runtime_dir).unwrap();

        // Missing cache -> stale and empty
        let missing = load_cached_status(&runtime_dir);
        assert!(missing.quota_cache.is_none());
        assert!(missing.persona_matrix.assignments.is_empty());
        assert!(is_status_cache_stale(missing.quota_cache.as_ref(), 1000));

        // Write valid cache and matrix
        let cache = QuotaCache::new(
            1000,
            vec![ModelQuotaInfo {
                category: "Claude Models".to_string(),
                limit_type: "5-hour limit".to_string(),
                percentage_remaining: Some(75),
                is_exhausted: false,
                reset_time: Some("2000".to_string()),
            }],
        );
        cache.write_to_file(&runtime_dir).unwrap();

        let mut matrix = PersonaMatrix::default();
        matrix.assignments.insert(
            "smith".to_string(),
            PersonaModelConfig {
                model: "claude-sonnet-4-6".to_string(),
                effort: "medium".to_string(),
            },
        );
        matrix.write_to_file(&runtime_dir).unwrap();

        let loaded = load_cached_status(&runtime_dir);
        assert!(loaded.quota_cache.is_some());
        assert_eq!(
            loaded.persona_matrix.get("smith").unwrap().model,
            "claude-sonnet-4-6"
        );
        assert!(!is_status_cache_stale(loaded.quota_cache.as_ref(), 1100));
        assert!(is_status_cache_stale(
            loaded.quota_cache.as_ref(),
            1000 + DEFAULT_QUOTA_CACHE_TTL_SECS
        ));
    }
}

mod when_running_status_command {
    use super::*;

    #[test]
    fn should_succeed_with_empty_manifest() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();
        let manifest = r#"{"project":"Test","version":"1","specifications":[]}"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        let res = super::super::run_with_writer_and_provider(
            path,
            &mut Vec::new(),
            &forge_core::pure::model_resolution::NoopModelQuotaProvider,
        );
        assert!(res.is_ok());
    }

    #[tokio::test]
    async fn should_succeed_with_comprehensive_manifest_data() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();

        // Setup specifications and blueprints on disk for populate_computed_statuses
        let s1_tasks = reg_dir.join("specifications/S1/blueprints/B1/tasks");
        fs::create_dir_all(&s1_tasks).unwrap();
        let t1 = forge_core::registry::Task {
            id: "T1".to_string(),
            status: TaskStatus::InProgress,
            ..Default::default()
        };
        fs::write(s1_tasks.join("T1.md"), t1.to_markdown()).unwrap();

        let s2_tasks = reg_dir.join("specifications/S2/blueprints/B2/tasks");
        fs::create_dir_all(&s2_tasks).unwrap();
        let t2 = forge_core::registry::Task {
            id: "T2".to_string(),
            status: TaskStatus::Completed,
            ..Default::default()
        };
        fs::write(s2_tasks.join("T2.md"), t2.to_markdown()).unwrap();

        let s3_tasks = reg_dir.join("specifications/S3/blueprints/B3/tasks");
        fs::create_dir_all(&s3_tasks).unwrap();
        let t3 = forge_core::registry::Task {
            id: "T3".to_string(),
            status: TaskStatus::Pending,
            ..Default::default()
        };
        fs::write(s3_tasks.join("T3.md"), t3.to_markdown()).unwrap();

        let s4_tasks = reg_dir.join("specifications/S4/blueprints/B4/tasks");
        fs::create_dir_all(&s4_tasks).unwrap();
        let t4 = forge_core::registry::Task {
            id: "T4".to_string(),
            status: TaskStatus::Completed,
            ..Default::default()
        };
        fs::write(s4_tasks.join("T4.md"), t4.to_markdown()).unwrap();

        let manifest = Manifest {
            project: "Full Test".to_string(),
            version: "1.2.3".to_string(),
            production_schedule: Some(vec!["S1".to_string()]),
            specifications: vec![
                SpecificationEntry {
                    id: "S1".to_string(),
                    title: "Focus".to_string(),
                    blueprints: vec![BlueprintEntry {
                        id: "B1".to_string(),
                        tasks: vec![TaskEntry {
                            id: "T1".to_string(),
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S2".to_string(),
                    title: "Backlog".to_string(),
                    blueprints: vec![BlueprintEntry {
                        id: "B2".to_string(),
                        tasks: vec![TaskEntry {
                            id: "T2".to_string(),
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S3".to_string(),
                    title: "Strategic".to_string(),
                    blueprints: vec![BlueprintEntry {
                        id: "B3".to_string(),
                        tasks: vec![TaskEntry {
                            id: "T3".to_string(),
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S4".to_string(),
                    title: "Completed".to_string(),
                    blueprints: vec![BlueprintEntry {
                        id: "B4".to_string(),
                        tasks: vec![TaskEntry {
                            id: "T4".to_string(),
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        fs::write(
            reg_dir.join("manifest.json"),
            serde_json::to_string(&manifest).unwrap(),
        )
        .unwrap();

        let res = super::super::run_with_writer_and_provider(
            path,
            &mut Vec::new(),
            &forge_core::pure::model_resolution::NoopModelQuotaProvider,
        );
        assert!(res.is_ok());
    }

    #[test]
    fn should_report_error_if_manifest_is_not_found() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let res = super::super::run_with_writer_and_provider(
            path,
            &mut Vec::new(),
            &forge_core::pure::model_resolution::NoopModelQuotaProvider,
        );
        let err = res.unwrap_err();
        assert!(err.to_string().contains("Manifest not found"));
    }

    #[test]
    fn should_report_error_if_manifest_is_invalid() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();
        fs::write(reg_dir.join("manifest.json"), "invalid json").unwrap();

        let res = super::super::run_with_writer_and_provider(
            path,
            &mut Vec::new(),
            &forge_core::pure::model_resolution::NoopModelQuotaProvider,
        );
        assert!(res.is_err());
    }

    #[test]
    fn should_report_registry_consistency_warnings() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();

        // Manifest with a task that doesn't exist on disk
        let manifest = r#"{
            "project":"T",
            "version":"1",
            "vision": { "status": "APPROVED" },
            "specifications":[
                {
                    "id":"S0001",
                    "title":"S1",
                    "blueprints":[
                        {
                            "id":"B001",
                            "title":"B1",
                            "tasks":[{"id":"T01","title":"T1"}]
                        }
                    ]
                }
            ]
        }"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        let mut buffer = Vec::new();
        let res = super::super::run_with_writer_and_provider(
            path,
            &mut buffer,
            &forge_core::pure::model_resolution::NoopModelQuotaProvider,
        );
        assert!(res.is_ok());

        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Registry Consistency Warnings"));
        assert!(output.contains("MISSING_FILE: Task S0001/B001/T01"));
    }

    #[tokio::test]
    async fn should_report_backlog_and_strategic_specification_counts() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();

        let manifest = Manifest {
            project: "Backlog Test".to_string(),
            version: "1.0.0".to_string(),
            production_schedule: Some(vec!["S1".to_string()]),
            specifications: vec![
                SpecificationEntry {
                    id: "S1".to_string(),
                    title: "Focus".to_string(),
                    blueprints: vec![BlueprintEntry {
                        id: "B1".to_string(),
                        tasks: vec![TaskEntry {
                            id: "T1".to_string(),
                            computed_status: TaskStatus::InProgress,
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S2".to_string(),
                    title: "Backlog".to_string(),
                    blueprints: vec![BlueprintEntry {
                        id: "B2".to_string(),
                        tasks: vec![TaskEntry {
                            id: "T2".to_string(),
                            computed_status: TaskStatus::Pending,
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S3".to_string(),
                    title: "Strategic".to_string(),
                    blueprints: vec![],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        fs::write(
            reg_dir.join("manifest.json"),
            serde_json::to_string(&manifest).unwrap(),
        )
        .unwrap();

        let mut buffer = Vec::new();
        let res = super::super::run_with_writer_and_provider(
            path,
            &mut buffer,
            &forge_core::pure::model_resolution::NoopModelQuotaProvider,
        );
        assert!(res.is_ok());
        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Facility Backlog (1)"));
        assert!(output.contains("Strategic Backlog (1)"));
    }

    #[tokio::test]
    async fn should_report_all_specs_in_output_correctly() {
        let tmp = tempdir().unwrap();
        let root = tmp.path();

        // Setup registry with multiple specs
        let registry_dir = root.join("forge/registry");
        std::fs::create_dir_all(&registry_dir).unwrap();

        let manifest_content = r#"{
            "project":"T",
            "version":"1",
            "specifications":[
                {"id":"S1","title":"S1","blueprints":[{"id":"B1","title":"B1","tasks":[{"id":"T1","title":"T1","status":"COMPLETED"}]}]},
                {"id":"S2","title":"S2","blueprints":[{"id":"B1","title":"B1","tasks":[{"id":"T1","title":"T1","status":"READY"}]}]},
                {"id":"S3","title":"S3","blueprints":[{"id":"B1","title":"B1","tasks":[{"id":"T1","title":"T1","status":"PENDING"}]}]}
            ]
        }"#;
        std::fs::write(registry_dir.join("manifest.json"), manifest_content).unwrap();
        std::fs::write(registry_dir.join("vision.md"), "# Vision").unwrap();

        let mut writer = Vec::new();
        let res = crate::commands::status::run_with_writer_and_provider(
            root.to_path_buf(),
            &mut writer,
            &forge_core::pure::model_resolution::NoopModelQuotaProvider,
        );
        assert!(res.is_ok(), "Status run failed with: {:?}", res.err());

        let output = String::from_utf8(writer).unwrap();
        assert!(output.contains("S1"));
        assert!(output.contains("S2"));
        assert!(output.contains("S3"));
    }

    #[tokio::test]
    async fn should_report_ears_syntax_warnings_and_progress() {
        let tmp = tempdir().unwrap();
        let root = tmp.path();

        // Setup registry
        let registry_dir = root.join("forge/registry");
        let specs_dir = registry_dir.join("specifications");
        std::fs::create_dir_all(&specs_dir).unwrap();

        let manifest_content = r#"{
            "project":"Hardening",
            "version":"1.2.3",
            "specifications":[
                {
                    "id":"S1",
                    "title":"Completed Spec",
                    "blueprints":[{"id":"B1","title":"B1","tasks":[{"id":"T1","title":"T1","status":"COMPLETED"}]}]
                },
                {
                    "id":"S2",
                    "title":"Focus Spec",
                    "blueprints":[
                        {
                            "id":"B1",
                            "title":"B1",
                            "tasks":[
                                {"id":"T1","title":"T1","status":"COMPLETED"},
                                {"id":"T2","title":"T2","status":"READY"}
                            ]
                        }
                    ]
                },
                {
                    "id":"S3",
                    "title":"Strategic Spec",
                    "blueprints":[]
                },
                {
                    "id":"S4",
                    "title":"Backlog Spec",
                    "blueprints":[
                        {
                            "id":"B1",
                            "title":"B1",
                            "tasks":[
                                {"id":"T1","title":"T1","status":"COMPLETED"},
                                {"id":"T2","title":"T2","status":"PENDING"}
                            ]
                        }
                    ]
                }
            ],
            "production_schedule": ["S2"]
        }"#;
        std::fs::write(registry_dir.join("manifest.json"), manifest_content).unwrap();
        std::fs::write(registry_dir.join("vision.md"), "# Vision").unwrap();

        // Create mandatory design docs for S2 to enable task syncing
        let s2_dir = specs_dir.join("S2");
        std::fs::create_dir_all(s2_dir.join("blueprints/B1/tasks")).unwrap();
        std::fs::write(s2_dir.join("specification.md"), "# S2").unwrap();
        std::fs::write(s2_dir.join("blueprints/B1/blueprint.md"), "# B1").unwrap();

        // Create a task file with invalid EARS to trigger warnings
        let t2_path = s2_dir.join("blueprints/B1/tasks/T2.md");
        let invalid_task = r"# T2: T2
## 1. EARS REQUIREMENTS
- The system SHALL fail because this is not EARS compliant.
";
        std::fs::write(t2_path, invalid_task).unwrap();

        let mut writer = Vec::new();
        let res = crate::commands::status::run_with_writer_and_provider(
            root.to_path_buf(),
            &mut writer,
            &forge_core::pure::model_resolution::NoopModelQuotaProvider,
        );
        assert!(res.is_ok(), "Status run failed: {:?}", res.err());

        let output = String::from_utf8(writer).unwrap();
        assert!(output.contains("Hardening"));
        assert!(output.contains("v1.2.3"));
        assert!(output.contains("Production Focus:")); // S2
        assert!(output.contains("Facility Archive (1)")); // S1
        assert!(output.contains("Strategic Spec")); // S3 in Strategic
        assert!(output.contains("Backlog Spec")); // S4 in Backlog
        assert!(output.contains("■■■■■")); // Progress bar for S4
        assert!(output.contains("Invalid EARS syntax"));
    }

    struct FailingWriter;
    impl std::io::Write for FailingWriter {
        fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("forced failure"))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn should_report_io_error_if_writer_fails() {
        let tmp = tempdir().unwrap();
        let root = tmp.path();
        let registry_dir = root.join("forge/registry");
        std::fs::create_dir_all(&registry_dir).unwrap();
        std::fs::write(
            registry_dir.join("manifest.json"),
            r#"{"project":"P","version":"1","specifications":[]}"#,
        )
        .unwrap();

        let mut writer = FailingWriter;
        let res = crate::commands::status::run_with_writer_and_provider(
            root.to_path_buf(),
            &mut writer,
            &forge_core::pure::model_resolution::NoopModelQuotaProvider,
        );
        assert!(res.is_err());
    }

    struct SlowTrackingProvider {
        calls: std::sync::atomic::AtomicUsize,
        delay: std::time::Duration,
        usage_response: Option<String>,
    }

    impl forge_core::pure::model_resolution::ModelQuotaProvider for SlowTrackingProvider {
        fn fetch_usage_output(&self, _bin_path: &str) -> Option<String> {
            self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            std::thread::sleep(self.delay);
            self.usage_response.clone()
        }
        fn fetch_models_output(&self, _bin_path: &str) -> Option<String> {
            self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            std::thread::sleep(self.delay);
            None
        }
        fn execute_classification_prompt(&self, _bin_path: &str, _prompt: &str) -> Option<String> {
            self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            std::thread::sleep(self.delay);
            None
        }
    }

    #[test]
    fn should_render_cached_dashboard_under_50ms_without_calling_provider_when_cache_is_valid() {
        use forge_core::pure::model_resolution::{
            ModelQuotaInfo, PersonaMatrix, PersonaModelConfig, QuotaCache,
        };

        let tmp = tempdir().unwrap();
        let root = tmp.path();
        let registry_dir = root.join("forge/registry");
        let runtime_dir = root.join("forge/_runtime");
        fs::create_dir_all(&registry_dir).unwrap();
        fs::create_dir_all(&runtime_dir).unwrap();

        fs::write(
            registry_dir.join("manifest.json"),
            r#"{"project":"InstantStatus","version":"1.0.0","specifications":[]}"#,
        )
        .unwrap();

        let now_epoch = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let valid_cache = QuotaCache::new(
            now_epoch,
            vec![ModelQuotaInfo {
                category: "Gemini Pro Models".to_string(),
                limit_type: "5-hour limit".to_string(),
                percentage_remaining: Some(90),
                is_exhausted: false,
                reset_time: Some((now_epoch + 3600).to_string()),
            }],
        );
        valid_cache.write_to_file(&runtime_dir).unwrap();

        let mut matrix = PersonaMatrix {
            adversarial_pairing_active: true,
            ..Default::default()
        };
        matrix.assignments.insert(
            "inspector".to_string(),
            PersonaModelConfig {
                model: "gemini-3-7-pro".to_string(),
                effort: "high".to_string(),
            },
        );
        matrix.write_to_file(&runtime_dir).unwrap();

        let provider = SlowTrackingProvider {
            calls: std::sync::atomic::AtomicUsize::new(0),
            delay: std::time::Duration::from_millis(250),
            usage_response: None,
        };

        let mut writer = Vec::new();
        let start = std::time::Instant::now();
        let res = crate::commands::status::run_status(
            root.to_path_buf(),
            &mut writer,
            &provider,
            true,
        );
        let elapsed = start.elapsed();

        assert!(res.is_ok());
        assert!(
            elapsed < std::time::Duration::from_millis(50),
            "Expected execution under 50ms, took {elapsed:?}"
        );
        assert_eq!(
            provider.calls.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "Provider must not be called when quota cache is fresh"
        );

        let output = String::from_utf8(writer).unwrap();
        let plain = console::strip_ansi_codes(&output);
        assert!(plain.contains("InstantStatus"));
        assert!(plain.contains("Gemini Pro Models"));
        assert!(plain.contains("90% remaining"));
        assert!(plain.contains("gemini-3-7-pro"));
        assert!(plain.contains("[Adversarial: Active]"));
    }

    #[test]
    fn should_spawn_background_refresh_with_spinner_and_persist_updated_cache_when_stale_on_interactive_terminal() {
        use forge_core::pure::model_resolution::{ModelQuotaInfo, QuotaCache};

        let tmp = tempdir().unwrap();
        let root = tmp.path();
        let registry_dir = root.join("forge/registry");
        let runtime_dir = root.join("forge/_runtime");
        fs::create_dir_all(&registry_dir).unwrap();
        fs::create_dir_all(&runtime_dir).unwrap();

        fs::write(
            registry_dir.join("manifest.json"),
            r#"{"project":"InteractiveRefresh","version":"1.0.0","specifications":[]}"#,
        )
        .unwrap();

        // Stale cache (epoch = 100)
        let stale_cache = QuotaCache::new(
            100,
            vec![ModelQuotaInfo {
                category: "Claude Models".to_string(),
                limit_type: "5-hour limit".to_string(),
                percentage_remaining: Some(80),
                is_exhausted: false,
                reset_time: Some("200".to_string()),
            }],
        );
        stale_cache.write_to_file(&runtime_dir).unwrap();

        let provider = SlowTrackingProvider {
            calls: std::sync::atomic::AtomicUsize::new(0),
            delay: std::time::Duration::from_millis(25),
            usage_response: Some(
                "Claude Models\t5-hour limit\t0%\t2026-07-17T16:10:26Z\nGemini Pro Models\t5-hour limit\t95%\t2026-07-17T18:00:00Z".to_string(),
            ),
        };

        let mut writer = Vec::new();
        let res = crate::commands::status::run_status(
            root.to_path_buf(),
            &mut writer,
            &provider,
            true,
        );
        assert!(res.is_ok());
        assert!(
            provider.calls.load(std::sync::atomic::Ordering::SeqCst) >= 1,
            "Provider should be invoked in background when cache is stale on interactive terminal"
        );

        let output = String::from_utf8(writer).unwrap();
        let plain = console::strip_ansi_codes(&output);
        // Initial cached dashboard rendered immediately
        assert!(plain.contains("80% remaining"));
        // Progress indicator emitted during background refresh
        assert!(plain.contains("Refreshing model quota telemetry in background..."));
        // Updated quota table rendered when background task completes
        assert!(plain.contains("0% (EXHAUSTED)"));
        assert!(plain.contains("95% remaining"));

        // Updated cache persisted to disk
        let persisted = QuotaCache::read_from_file(&runtime_dir).expect("cache should be persisted");
        assert!(persisted.last_fetched_epoch > 100);
        assert_eq!(persisted.quotas.len(), 2);
        assert!(persisted.quotas[0].is_exhausted);
        assert_eq!(persisted.quotas[1].percentage_remaining, Some(95));
    }

    #[test]
    fn should_render_cached_data_without_escape_codes_or_background_tasks_in_non_interactive_pipe() {
        use forge_core::pure::model_resolution::{
            ModelQuotaInfo, PersonaMatrix, PersonaModelConfig, QuotaCache,
        };

        let tmp = tempdir().unwrap();
        let root = tmp.path();
        let registry_dir = root.join("forge/registry");
        let runtime_dir = root.join("forge/_runtime");
        fs::create_dir_all(&registry_dir).unwrap();
        fs::create_dir_all(&runtime_dir).unwrap();

        fs::write(
            registry_dir.join("manifest.json"),
            r#"{"project":"PipeStatus","version":"1.0.0","specifications":[]}"#,
        )
        .unwrap();

        // Stale cache on disk
        let stale_cache = QuotaCache::new(
            50,
            vec![ModelQuotaInfo {
                category: "Claude Models".to_string(),
                limit_type: "5-hour limit".to_string(),
                percentage_remaining: Some(40),
                is_exhausted: false,
                reset_time: Some("100".to_string()),
            }],
        );
        stale_cache.write_to_file(&runtime_dir).unwrap();

        let mut matrix = PersonaMatrix {
            adversarial_pairing_active: true,
            ..Default::default()
        };
        matrix.assignments.insert(
            "smith".to_string(),
            PersonaModelConfig {
                model: "claude-sonnet-4-6".to_string(),
                effort: "medium".to_string(),
            },
        );
        matrix.assignments.insert(
            "auditor".to_string(),
            PersonaModelConfig {
                model: "gemini-3-7-pro".to_string(),
                effort: "high".to_string(),
            },
        );
        matrix.assignments.insert(
            "chief".to_string(),
            PersonaModelConfig {
                model: "gemini-3-7-pro".to_string(),
                effort: "high".to_string(),
            },
        );
        matrix.write_to_file(&runtime_dir).unwrap();

        let provider = SlowTrackingProvider {
            calls: std::sync::atomic::AtomicUsize::new(0),
            delay: std::time::Duration::from_millis(50),
            usage_response: Some("Claude Models\t5-hour limit\t0%\t2026-07-17T16:10:26Z".to_string()),
        };

        console::set_colors_enabled(true);
        let mut writer = Vec::new();
        let res = crate::commands::status::run_status(
            root.to_path_buf(),
            &mut writer,
            &provider,
            false,
        );
        assert!(res.is_ok());
        assert_eq!(
            provider.calls.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "Non-interactive pipe must not spawn background tasks even when cache is stale"
        );

        let output = String::from_utf8(writer).unwrap();
        assert!(
            !output.contains('\x1b'),
            "Non-interactive pipe output must not contain ANSI escape codes, got: {output:?}"
        );
        assert!(output.contains("40% remaining"));
        assert!(!output.contains("Refreshing model quota telemetry in background..."));

        // Verify deterministic sorted order of persona assignments: auditor -> chief -> smith
        let auditor_pos = output.find("auditor").expect("auditor present");
        let chief_pos = output.find("chief").expect("chief present");
        let smith_pos = output.find("smith").expect("smith present");
        assert!(auditor_pos < chief_pos && chief_pos < smith_pos);
    }

    #[test]
    fn should_recover_gracefully_when_background_refresh_fails_and_preserve_existing_cache() {
        use forge_core::pure::model_resolution::{ModelQuotaInfo, QuotaCache};

        let tmp = tempdir().unwrap();
        let root = tmp.path();
        let registry_dir = root.join("forge/registry");
        let runtime_dir = root.join("forge/_runtime");
        fs::create_dir_all(&registry_dir).unwrap();
        fs::create_dir_all(&runtime_dir).unwrap();

        fs::write(
            registry_dir.join("manifest.json"),
            r#"{"project":"RecoveryStatus","version":"1.0.0","specifications":[]}"#,
        )
        .unwrap();

        let stale_cache = QuotaCache::new(
            75,
            vec![ModelQuotaInfo {
                category: "Claude Models".to_string(),
                limit_type: "5-hour limit".to_string(),
                percentage_remaining: Some(60),
                is_exhausted: false,
                reset_time: None,
            }],
        );
        stale_cache.write_to_file(&runtime_dir).unwrap();

        let provider = SlowTrackingProvider {
            calls: std::sync::atomic::AtomicUsize::new(0),
            delay: std::time::Duration::from_millis(5),
            usage_response: Some("   \n  ".to_string()),
        };

        let mut writer = Vec::new();
        let res = crate::commands::status::run_status(
            root.to_path_buf(),
            &mut writer,
            &provider,
            true,
        );
        assert!(res.is_ok());

        let output = String::from_utf8(writer).unwrap();
        let plain = console::strip_ansi_codes(&output);
        assert!(plain.contains("60% remaining"));
        assert!(plain.contains("Background quota refresh unavailable; retaining cached status."));

        let preserved = QuotaCache::read_from_file(&runtime_dir).unwrap();
        assert_eq!(preserved.last_fetched_epoch, 75);
        assert_eq!(preserved.quotas[0].percentage_remaining, Some(60));
    }
}

mod when_displaying_specification_details {
    use super::*;

    #[test]
    fn should_print_exhaustive_specification_details_without_panicking() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        let spec = SpecificationEntry {
            id: "S1".to_string(),
            title: "T1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                title: "B1 Title".to_string(),
                tasks: vec![
                    TaskEntry {
                        id: "T01".to_string(),
                        title: "Ready Task".to_string(),
                        computed_status: TaskStatus::Ready,
                        ..Default::default()
                    },
                    TaskEntry {
                        id: "T02".to_string(),
                        title: "InProgress Task".to_string(),
                        computed_status: TaskStatus::InProgress,
                        computed_phase: PulsePhase::Implementation,
                        ..Default::default()
                    },
                    TaskEntry {
                        id: "T03".to_string(),
                        title: "Completed Task".to_string(),
                        computed_status: TaskStatus::Completed,
                        ..Default::default()
                    },
                    TaskEntry {
                        id: "T04".to_string(),
                        title: "Stuck Task".to_string(),
                        computed_status: TaskStatus::Stuck,
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        };

        let mut writer = Vec::new();
        let res = display_spec_detail_with_writer(path, &spec, &mut writer);
        assert!(res.is_ok());
    }

    #[test]
    fn should_print_mocked_specification_details_without_panicking() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        let spec = SpecificationEntry {
            id: "S1".to_string(),
            title: "T1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                title: "B1 Title".to_string(),
                tasks: vec![TaskEntry {
                    id: "T01".to_string(),
                    title: "Task 1".to_string(),
                    status: TaskStatus::Ready,
                    computed_status: TaskStatus::Ready,
                    computed_phase: PulsePhase::Idle,
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };

        let mut writer = Vec::new();
        let res = display_spec_detail_with_writer(path, &spec, &mut writer);
        assert!(res.is_ok());
    }
}

mod when_formatting_statuses {
    use super::*;

    #[test]
    fn should_format_all_known_status_variants() {
        let variants = vec![
            "COMPLETED",
            "VERIFIED",
            "IN_PROGRESS",
            "IMPLEMENTATION",
            "REVIEW",
            "PROPOSED",
            "READY",
            "VERIFIED",
            "DEPRECATED",
            "STUCK",
            "DEAD-LETTER",
            "MISSING",
        ];
        for v in variants {
            let formatted = format_status(v);
            assert!(formatted.contains(v));
        }
        assert_eq!(format_status("UNKNOWN"), "UNKNOWN");
    }
}

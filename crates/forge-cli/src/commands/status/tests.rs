use forge_core::pure::model_resolution::{
    ModelQuotaInfo, ModelQuotaProvider, NoopModelQuotaProvider, PersonaMatrix, PersonaModelConfig,
    QuotaCache,
};
use forge_core::pure::task_machine::TaskStatus;
use forge_core::registry::manifest::TaskEntry;
use forge_core::registry::{BlueprintEntry, Manifest, SpecificationEntry};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tempfile::{TempDir, tempdir};

fn setup_workspace(manifest_json: &str) -> (TempDir, PathBuf, PathBuf, PathBuf) {
    let tmp = tempdir().unwrap();
    let root = tmp.path().to_path_buf();
    let registry_dir = root.join("forge/registry");
    let runtime_dir = root.join("forge/_runtime");
    fs::create_dir_all(&registry_dir).unwrap();
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(registry_dir.join("manifest.json"), manifest_json).unwrap();
    (tmp, root, registry_dir, runtime_dir)
}

fn make_spec(
    id: &str,
    title: &str,
    bp: &str,
    task: &str,
    status: TaskStatus,
) -> SpecificationEntry {
    SpecificationEntry {
        id: id.to_string(),
        title: title.to_string(),
        blueprints: vec![BlueprintEntry {
            id: bp.to_string(),
            tasks: vec![TaskEntry {
                id: task.to_string(),
                computed_status: status,
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn write_task_md(reg_dir: &Path, spec_id: &str, bp_id: &str, task_id: &str, status: TaskStatus) {
    let tasks_dir = reg_dir.join(format!("specifications/{spec_id}/blueprints/{bp_id}/tasks"));
    fs::create_dir_all(&tasks_dir).unwrap();
    let task = forge_core::registry::Task {
        id: task_id.to_string(),
        status,
        ..Default::default()
    };
    fs::write(tasks_dir.join(format!("{task_id}.md")), task.to_markdown()).unwrap();
}

fn write_single_quota_cache(
    runtime_dir: &Path,
    epoch: u64,
    category: &str,
    pct: u8,
    reset: Option<String>,
) {
    QuotaCache::new(
        epoch,
        vec![ModelQuotaInfo {
            category: category.to_string(),
            limit_type: "5-hour limit".to_string(),
            percentage_remaining: Some(pct),
            is_exhausted: pct == 0,
            reset_time: reset,
        }],
    )
    .write_to_file(runtime_dir)
    .unwrap();
}

mod when_running_status_command {
    use super::*;

    #[test]
    fn should_succeed_with_empty_manifest() {
        let (_tmp, path, _, _) =
            setup_workspace(r#"{"project":"Test","version":"1","specifications":[]}"#);
        let res = super::super::run_with_writer(path, &mut Vec::new());
        assert!(res.is_ok());
    }

    #[tokio::test]
    async fn should_succeed_with_comprehensive_manifest_data() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();

        for (spec_id, bp_id, task_id, status) in [
            ("S1", "B1", "T1", TaskStatus::InProgress),
            ("S2", "B2", "T2", TaskStatus::Completed),
            ("S3", "B3", "T3", TaskStatus::Pending),
            ("S4", "B4", "T4", TaskStatus::Completed),
        ] {
            write_task_md(&reg_dir, spec_id, bp_id, task_id, status);
        }

        let manifest = Manifest {
            project: "Full Test".to_string(),
            version: "1.2.3".to_string(),
            production_schedule: Some(vec!["S1".to_string()]),
            specifications: vec![
                make_spec("S1", "Focus", "B1", "T1", TaskStatus::Pending),
                make_spec("S2", "Backlog", "B2", "T2", TaskStatus::Pending),
                make_spec("S3", "Strategic", "B3", "T3", TaskStatus::Pending),
                make_spec("S4", "Completed", "B4", "T4", TaskStatus::Pending),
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
            &NoopModelQuotaProvider,
        );
        assert!(res.is_ok());
    }

    #[test]
    fn should_report_error_if_manifest_is_not_found() {
        let temp = tempdir().unwrap();
        let res = super::super::run_with_writer_and_provider(
            temp.path().to_path_buf(),
            &mut Vec::new(),
            &NoopModelQuotaProvider,
        );
        assert!(res.unwrap_err().to_string().contains("Manifest not found"));
    }

    #[test]
    fn should_report_error_if_manifest_is_invalid() {
        let (_tmp, path, _, _) = setup_workspace("invalid json");
        let res = super::super::run_with_writer_and_provider(
            path,
            &mut Vec::new(),
            &NoopModelQuotaProvider,
        );
        assert!(res.is_err());
    }

    #[test]
    fn should_report_registry_consistency_warnings() {
        let manifest = r#"{"project":"T","version":"1","vision":{"status":"APPROVED"},"specifications":[{"id":"S0001","title":"S1","blueprints":[{"id":"B001","title":"B1","tasks":[{"id":"T01","title":"T1"}]}]}]}"#;
        let (_tmp, path, _, _) = setup_workspace(manifest);

        let mut buffer = Vec::new();
        let res =
            super::super::run_with_writer_and_provider(path, &mut buffer, &NoopModelQuotaProvider);
        assert!(res.is_ok());

        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Registry Consistency Warnings"));
        assert!(output.contains("MISSING_FILE: Task S0001/B001/T01"));
    }

    #[tokio::test]
    async fn should_report_backlog_and_strategic_specification_counts() {
        let manifest = Manifest {
            project: "Backlog Test".to_string(),
            version: "1.0.0".to_string(),
            production_schedule: Some(vec!["S1".to_string()]),
            specifications: vec![
                make_spec("S1", "Focus", "B1", "T1", TaskStatus::InProgress),
                make_spec("S2", "Backlog", "B2", "T2", TaskStatus::Pending),
                SpecificationEntry {
                    id: "S3".to_string(),
                    title: "Strategic".to_string(),
                    blueprints: vec![],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let (_tmp, path, _, _) = setup_workspace(&serde_json::to_string(&manifest).unwrap());

        let mut buffer = Vec::new();
        let res =
            super::super::run_with_writer_and_provider(path, &mut buffer, &NoopModelQuotaProvider);
        assert!(res.is_ok());
        let output = String::from_utf8_lossy(&buffer);
        assert!(
            output.contains("Facility Backlog (1)") && output.contains("Strategic Backlog (1)")
        );
    }

    #[tokio::test]
    async fn should_report_all_specs_in_output_correctly() {
        let manifest_content = r#"{
            "project":"T","version":"1",
            "specifications":[
                {"id":"S1","title":"S1","blueprints":[{"id":"B1","title":"B1","tasks":[{"id":"T1","title":"T1","status":"COMPLETED"}]}]},
                {"id":"S2","title":"S2","blueprints":[{"id":"B1","title":"B1","tasks":[{"id":"T1","title":"T1","status":"READY"}]}]},
                {"id":"S3","title":"S3","blueprints":[{"id":"B1","title":"B1","tasks":[{"id":"T1","title":"T1","status":"PENDING"}]}]}
            ]
        }"#;
        let (_tmp, root, registry_dir, _) = setup_workspace(manifest_content);
        fs::write(registry_dir.join("vision.md"), "# Vision").unwrap();

        let mut writer = Vec::new();
        let res = crate::commands::status::run_with_writer_and_provider(
            root,
            &mut writer,
            &NoopModelQuotaProvider,
        );
        assert!(res.is_ok(), "Status run failed with: {:?}", res.err());

        let output = String::from_utf8(writer).unwrap();
        assert!(output.contains("S1") && output.contains("S2") && output.contains("S3"));
    }

    #[tokio::test]
    async fn should_report_ears_syntax_warnings_and_progress() {
        let manifest_content = r#"{
            "project":"Hardening","version":"1.2.3",
            "specifications":[
                {"id":"S1","title":"Completed Spec","blueprints":[{"id":"B1","title":"B1","tasks":[{"id":"T1","title":"T1","status":"COMPLETED"}]}]},
                {"id":"S2","title":"Focus Spec","blueprints":[{"id":"B1","title":"B1","tasks":[{"id":"T1","title":"T1","status":"COMPLETED"},{"id":"T2","title":"T2","status":"READY"}]}]},
                {"id":"S3","title":"Strategic Spec","blueprints":[]},
                {"id":"S4","title":"Backlog Spec","blueprints":[{"id":"B1","title":"B1","tasks":[{"id":"T1","title":"T1","status":"COMPLETED"},{"id":"T2","title":"T2","status":"PENDING"}]}]}
            ],
            "production_schedule": ["S2"]
        }"#;
        let (_tmp, root, registry_dir, _) = setup_workspace(manifest_content);
        fs::write(registry_dir.join("vision.md"), "# Vision").unwrap();

        let s2_dir = registry_dir.join("specifications/S2");
        fs::create_dir_all(s2_dir.join("blueprints/B1/tasks")).unwrap();
        fs::write(s2_dir.join("specification.md"), "# S2").unwrap();
        fs::write(s2_dir.join("blueprints/B1/blueprint.md"), "# B1").unwrap();
        fs::write(
            s2_dir.join("blueprints/B1/tasks/T2.md"),
            "# T2: T2\n## 1. EARS REQUIREMENTS\n- The system SHALL fail because this is not EARS compliant.\n",
        )
        .unwrap();

        let mut writer = Vec::new();
        let res = crate::commands::status::run_with_writer_and_provider(
            root,
            &mut writer,
            &NoopModelQuotaProvider,
        );
        assert!(res.is_ok(), "Status run failed: {:?}", res.err());

        let output = String::from_utf8(writer).unwrap();
        for expected in [
            "Hardening",
            "v1.2.3",
            "Production Focus:",
            "Facility Archive (1)",
            "Strategic Spec",
            "Backlog Spec",
            "■■■■■",
            "Invalid EARS syntax",
        ] {
            assert!(output.contains(expected), "missing {expected}");
        }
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
        let (_tmp, root, _, _) =
            setup_workspace(r#"{"project":"P","version":"1","specifications":[]}"#);
        let mut writer = FailingWriter;
        let res = crate::commands::status::run_with_writer_and_provider(
            root,
            &mut writer,
            &NoopModelQuotaProvider,
        );
        assert!(res.is_err());
    }

    struct SlowTrackingProvider {
        calls: AtomicUsize,
        delay: Duration,
        usage_response: Option<String>,
    }

    impl ModelQuotaProvider for SlowTrackingProvider {
        fn fetch_usage_output(&self, _bin_path: &str) -> Option<String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(self.delay);
            self.usage_response.clone()
        }
        fn fetch_models_output(&self, _bin_path: &str) -> Option<String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(self.delay);
            None
        }
        fn execute_classification_prompt(&self, _bin_path: &str, _prompt: &str) -> Option<String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(self.delay);
            None
        }
    }

    #[test]
    fn should_render_cached_dashboard_under_50ms_without_calling_provider_when_cache_is_valid() {
        let (_tmp, root, _, runtime_dir) =
            setup_workspace(r#"{"project":"InstantStatus","version":"1.0.0","specifications":[]}"#);

        let now_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        write_single_quota_cache(
            &runtime_dir,
            now_epoch,
            "Gemini Pro Models",
            90,
            Some((now_epoch + 3600).to_string()),
        );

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
            calls: AtomicUsize::new(0),
            delay: Duration::from_millis(250),
            usage_response: None,
        };

        let mut writer = Vec::new();
        let start = Instant::now();
        let res = crate::commands::status::run_status(root, &mut writer, &provider, true);
        let elapsed = start.elapsed();

        assert!(res.is_ok());
        assert!(elapsed < Duration::from_millis(50));
        assert_eq!(provider.calls.load(Ordering::SeqCst), 0);

        let plain = console::strip_ansi_codes(&String::from_utf8(writer).unwrap()).to_string();
        for expected in [
            "InstantStatus",
            "Gemini Pro Models",
            "90% remaining",
            "gemini-3-7-pro",
            "[Adversarial: Active]",
        ] {
            assert!(plain.contains(expected));
        }
    }

    #[test]
    fn should_spawn_background_refresh_with_spinner_and_persist_updated_cache_when_stale_on_interactive_terminal()
     {
        let (_tmp, root, _, runtime_dir) = setup_workspace(
            r#"{"project":"InteractiveRefresh","version":"1.0.0","specifications":[]}"#,
        );
        write_single_quota_cache(&runtime_dir, 100, "Claude Models", 80, Some("200".into()));

        let provider = SlowTrackingProvider {
            calls: AtomicUsize::new(0),
            delay: Duration::from_millis(25),
            usage_response: Some(
                "Claude Models\t5-hour limit\t0%\t2026-07-17T16:10:26Z\nGemini Pro Models\t5-hour limit\t95%\t2026-07-17T18:00:00Z".into(),
            ),
        };

        let mut writer = Vec::new();
        let res = crate::commands::status::run_status(root, &mut writer, &provider, true);
        assert!(res.is_ok());
        assert!(provider.calls.load(Ordering::SeqCst) >= 1);

        let plain = console::strip_ansi_codes(&String::from_utf8(writer).unwrap()).to_string();
        for expected in [
            "Refreshing model quota telemetry in background...",
            "0% (EXHAUSTED)",
            "95% remaining",
        ] {
            assert!(plain.contains(expected));
        }
        assert!(!plain.contains("80% remaining"));

        let persisted =
            QuotaCache::read_from_file(&runtime_dir).expect("cache should be persisted");
        assert!(persisted.last_fetched_epoch > 100);
        assert_eq!(persisted.quotas.len(), 2);
        assert!(persisted.quotas[0].is_exhausted);
        assert_eq!(persisted.quotas[1].percentage_remaining, Some(95));
    }

    struct ReclassifyingTrackingProvider {
        calls: AtomicUsize,
        usage_response: Option<String>,
        models_response: Option<String>,
        ai_response: Option<String>,
    }

    impl ModelQuotaProvider for ReclassifyingTrackingProvider {
        fn fetch_usage_output(&self, _bin_path: &str) -> Option<String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.usage_response.clone()
        }

        fn fetch_models_output(&self, _bin_path: &str) -> Option<String> {
            self.models_response.clone()
        }

        fn execute_classification_prompt(&self, _bin_path: &str, _prompt: &str) -> Option<String> {
            self.ai_response.clone()
        }
    }

    #[test]
    fn should_rework_persona_matrix_when_model_quota_refreshes_on_interactive_terminal() {
        let (_tmp, root, _, runtime_dir) =
            setup_workspace(r#"{"project":"MatrixRework","version":"1.0.0","specifications":[]}"#);
        write_single_quota_cache(&runtime_dir, 100, "Claude Models", 80, Some("200".into()));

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
        matrix.write_to_file(&runtime_dir).unwrap();

        let provider = ReclassifyingTrackingProvider {
            calls: AtomicUsize::new(0),
            usage_response: Some(
                "Claude Models\t5-hour limit\t0%\t2026-07-17T16:10:26Z\nGemini Pro Models\t5-hour limit\t95%\t2026-07-17T18:00:00Z".into(),
            ),
            models_response: Some("gemini-3.7-flash\nclaude-sonnet-4-6".into()),
            ai_response: Some(
                r#"{"assignments":{"smith":{"model":"gemini-3.7-flash","effort":"medium"}},"adversarial_pairing_active":false}"#.into(),
            ),
        };

        let mut writer = Vec::new();
        let res = crate::commands::status::run_status(root, &mut writer, &provider, true);
        assert!(res.is_ok());
        assert!(provider.calls.load(Ordering::SeqCst) >= 1);

        let plain = console::strip_ansi_codes(&String::from_utf8(writer).unwrap()).to_string();
        assert!(plain.contains("gemini-3.7-flash"));
        assert!(!plain.contains("claude-sonnet-4-6"));

        let updated_matrix =
            PersonaMatrix::read_from_file(&runtime_dir).expect("matrix should be persisted");
        assert_eq!(
            updated_matrix
                .assignments
                .get("smith")
                .map(|c| c.model.as_str()),
            Some("gemini-3.7-flash")
        );
    }

    #[test]
    fn should_render_cached_data_without_escape_codes_or_background_tasks_in_non_interactive_pipe()
    {
        let (_tmp, root, _, runtime_dir) =
            setup_workspace(r#"{"project":"PipeStatus","version":"1.0.0","specifications":[]}"#);
        write_single_quota_cache(&runtime_dir, 50, "Claude Models", 40, Some("100".into()));

        let mut matrix = PersonaMatrix {
            adversarial_pairing_active: true,
            ..Default::default()
        };
        for (name, model, effort) in [
            ("smith", "claude-sonnet-4-6", "medium"),
            ("auditor", "gemini-3-7-pro", "high"),
            ("chief", "gemini-3-7-pro", "high"),
        ] {
            matrix.assignments.insert(
                name.to_string(),
                PersonaModelConfig {
                    model: model.to_string(),
                    effort: effort.to_string(),
                },
            );
        }
        matrix.write_to_file(&runtime_dir).unwrap();

        let provider = SlowTrackingProvider {
            calls: AtomicUsize::new(0),
            delay: Duration::from_millis(50),
            usage_response: Some("Claude Models\t5-hour limit\t0%\t2026-07-17T16:10:26Z".into()),
        };

        console::set_colors_enabled(true);
        let mut writer = Vec::new();
        let res = crate::commands::status::run_status(root, &mut writer, &provider, false);
        assert!(res.is_ok());
        assert_eq!(provider.calls.load(Ordering::SeqCst), 0);

        let output = String::from_utf8(writer).unwrap();
        assert!(!output.contains('\x1b'));
        assert!(output.contains("40% remaining"));
        assert!(!output.contains("Refreshing model quota telemetry in background..."));

        let auditor_pos = output.find("auditor").unwrap();
        let chief_pos = output.find("chief").unwrap();
        let smith_pos = output.find("smith").unwrap();
        assert!(auditor_pos < chief_pos && chief_pos < smith_pos);
    }

    #[test]
    fn should_recover_gracefully_when_background_refresh_fails_and_preserve_existing_cache() {
        let (_tmp, root, _, runtime_dir) = setup_workspace(
            r#"{"project":"RecoveryStatus","version":"1.0.0","specifications":[]}"#,
        );
        write_single_quota_cache(&runtime_dir, 75, "Claude Models", 60, None);

        let provider = SlowTrackingProvider {
            calls: AtomicUsize::new(0),
            delay: Duration::from_millis(5),
            usage_response: Some("   \n  ".to_string()),
        };

        let mut writer = Vec::new();
        let res = crate::commands::status::run_status(root, &mut writer, &provider, true);
        assert!(res.is_ok());

        let plain = console::strip_ansi_codes(&String::from_utf8(writer).unwrap()).to_string();
        assert!(plain.contains("60% remaining"));
        assert!(plain.contains("Background quota refresh unavailable; retaining cached status."));

        let preserved = QuotaCache::read_from_file(&runtime_dir).unwrap();
        assert_eq!(preserved.last_fetched_epoch, 75);
        assert_eq!(preserved.quotas[0].percentage_remaining, Some(60));
    }
}

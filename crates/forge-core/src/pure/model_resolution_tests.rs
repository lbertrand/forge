use super::*;

#[test]
fn should_build_classification_prompt() {
    let sample_models = "model-a   Model A (Fast)\nmodel-b   Model B (Pro)";
    let prompt = build_classification_prompt(sample_models, None);
    assert!(prompt.contains("FORGE PERSONA MODEL RESOLUTION PROTOCOL"));
    assert!(prompt.contains("model-a   Model A (Fast)"));
}

#[test]
fn should_parse_usage_output() {
    let sample_usage = "Gemini Models\tWeekly Limit Remaining\t51%\t2026-08-18T20:37:06Z\nClaude and GPT models\tWeekly Limit Remaining\t0%\t2026-08-18T22:43:50Z";
    let parsed = parse_usage_output(sample_usage);
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0].category, "Gemini Models");
    assert_eq!(parsed[0].percentage_remaining, Some(51));
    assert!(!parsed[0].is_exhausted);

    assert_eq!(parsed[1].category, "Claude and GPT models");
    assert_eq!(parsed[1].percentage_remaining, Some(0));
    assert!(parsed[1].is_exhausted);

    let prompt = build_classification_prompt("model-a", Some(sample_usage));
    assert!(prompt.contains("Claude and GPT models"));
    assert!(prompt.contains("EXHAUSTED"));
}

#[test]
fn should_parse_ai_matrix_json() {
    let json_payload = r#"{
  "assignments": {
    "smith": { "model": "model-a", "effort": "medium" },
    "inspector": { "model": "model-b", "effort": "high" }
  },
  "adversarial_pairing_active": true
}"#;
    let matrix = parse_ai_matrix_json(json_payload).expect("Failed to parse JSON");
    assert!(matrix.adversarial_pairing_active);
    assert_eq!(matrix.get("smith").unwrap().model, "model-a");
    assert_eq!(matrix.get("inspector").unwrap().model, "model-b");
}

#[test]
fn should_parse_fenced_markdown_json() {
    let fenced_json = r#"```json
{
  "assignments": {
    "smith": { "model": "model-a", "effort": "low" }
  },
  "adversarial_pairing_active": false
}
```"#;
    let matrix = parse_ai_matrix_json(fenced_json).expect("Failed to parse fenced JSON");
    assert!(!matrix.adversarial_pairing_active);
    assert_eq!(matrix.get("smith").unwrap().model, "model-a");
}

#[test]
fn should_parse_json_with_surrounding_commentary() {
    let response = r#"Here is the requested model resolution matrix:
```json
{
  "assignments": {
    "smith": { "model": "gemini-3.7-flash-medium", "effort": "medium" },
    "inspector": { "model": "claude-sonnet-4-6", "effort": "high" }
  },
  "adversarial_pairing_active": true
}
```
Please let me know if you need changes."#;
    let matrix = parse_ai_matrix_json(response).expect("Failed to parse response with commentary");
    assert!(matrix.adversarial_pairing_active);
    assert_eq!(
        matrix.get("smith").unwrap().model,
        "gemini-3.7-flash-medium"
    );
    assert_eq!(matrix.get("inspector").unwrap().model, "claude-sonnet-4-6");
}

#[test]
fn should_identify_models_that_support_effort() {
    assert!(supports_effort(Some("gemini-3.6-flash-medium")));
    assert!(supports_effort(Some("gemini-3.1-pro-high")));
    assert!(supports_effort(None));

    assert!(!supports_effort(Some("claude-sonnet-4-6")));
    assert!(!supports_effort(Some("claude-opus-4-6-thinking")));
    assert!(!supports_effort(Some("gpt-4o")));
}

struct MockProvider {
    usage: Option<String>,
    models: Option<String>,
    ai_response: Option<String>,
}

impl ModelQuotaProvider for MockProvider {
    fn fetch_usage_output(&self, _bin_path: &str) -> Option<String> {
        self.usage.clone()
    }
    fn fetch_models_output(&self, _bin_path: &str) -> Option<String> {
        self.models.clone()
    }
    fn execute_classification_prompt(&self, _bin_path: &str, _prompt: &str) -> Option<String> {
        self.ai_response.clone()
    }
}

mod when_the_model_omits_optional_fields {
    use super::*;

    #[test]
    fn should_accept_a_response_without_adversarial_pairing_active() {
        let matrix =
            parse_ai_matrix_json(r#"{"assignments":{"smith":{"model":"m-1","effort":"high"}}}"#)
                .expect("a response without the flag must still parse");

        assert_eq!(matrix.get("smith").unwrap().model, "m-1");
        assert!(!matrix.adversarial_pairing_active);
    }

    #[test]
    fn should_accept_a_persona_without_an_effort_value() {
        let matrix = parse_ai_matrix_json(
            r#"{"assignments":{"smith":{"model":"m-1"}},"adversarial_pairing_active":true}"#,
        )
        .expect("a persona without an effort must still parse");

        let cfg = matrix.get("smith").unwrap();
        assert_eq!(cfg.model, "m-1");
        assert_eq!(cfg.effort, "");
        assert!(matrix.adversarial_pairing_active);
    }

    #[test]
    fn should_still_reject_a_response_with_no_assignments() {
        assert!(parse_ai_matrix_json(r#"{"adversarial_pairing_active":true}"#).is_none());
    }
}

#[test]
fn should_resolve_matrix_via_noop_provider_without_error() {
    let temp_dir = tempfile::tempdir().unwrap();
    let matrix = resolve_or_reclassify_matrix(temp_dir.path(), "agy", &NoopModelQuotaProvider);
    assert!(matrix.assignments.is_empty());
}

#[test]
fn should_reclassify_matrix_when_stale_model_detected() {
    let temp_dir = tempfile::tempdir().unwrap();
    let mut initial_matrix = PersonaMatrix::default();
    initial_matrix.assignments.insert(
        "smith".to_string(),
        PersonaModelConfig {
            model: "claude-opus-4-6-thinking".to_string(),
            effort: "high".to_string(),
        },
    );
    initial_matrix.write_to_file(temp_dir.path()).unwrap();

    let mock = MockProvider {
        usage: Some("Claude and GPT models\tWeekly Limit Remaining\t0%\t2026-08-18T22:43:50Z".to_string()),
        models: Some("gemini-3.6-flash   Gemini Flash".to_string()),
        ai_response: Some(r#"{"assignments":{"smith":{"model":"gemini-3.6-flash","effort":"medium"}},"adversarial_pairing_active":false}"#.to_string()),
    };

    let updated = resolve_or_reclassify_matrix(temp_dir.path(), "agy", &mock);
    assert_eq!(updated.get("smith").unwrap().model, "gemini-3.6-flash");
}

#[test]
fn should_resolve_with_pre_fetched_usage() {
    let temp_dir = tempfile::tempdir().unwrap();
    let mock = MockProvider {
        usage: None,
        models: Some("gemini-3.7-flash   Gemini Flash".to_string()),
        ai_response: Some(r#"{"assignments":{"smith":{"model":"gemini-3.7-flash","effort":"medium"}},"adversarial_pairing_active":false}"#.to_string()),
    };

    let matrix = resolve_or_reclassify_matrix_with_usage(
        temp_dir.path(),
        "agy",
        &mock,
        Some("Gemini Models\tWeekly Limit Remaining\t80%\t2026-08-26T21:04:52Z"),
    );
    assert_eq!(matrix.get("smith").unwrap().model, "gemini-3.7-flash");
}

fn create_test_matrix(adversarial: bool) -> PersonaMatrix {
    let mut matrix = PersonaMatrix {
        adversarial_pairing_active: adversarial,
        ..Default::default()
    };
    for p in MANDATORY_PERSONAS {
        let model = if *p == "inspector" || *p == "auditor" || *p == "chief" {
            if adversarial {
                "claude-sonnet-4-6"
            } else {
                "gemini-3.7-flash"
            }
        } else {
            "gemini-3.7-flash"
        };
        matrix.assignments.insert(
            p.to_string(),
            PersonaModelConfig {
                model: model.to_string(),
                effort: "medium".to_string(),
            },
        );
    }
    matrix
}

#[test]
fn should_parse_available_model_ids_and_compute_hash() {
    let output = "Fetching available models...\ngemini-3.7-flash-high\tGemini Flash\nclaude-sonnet-4-6\tClaude Sonnet\n";
    let ids = parse_available_model_ids(output);
    assert_eq!(ids, vec!["gemini-3.7-flash-high", "claude-sonnet-4-6"]);

    let hash1 = compute_catalog_hash(&ids);
    let hash2 = compute_catalog_hash(&[
        "claude-sonnet-4-6".to_string(),
        "gemini-3.7-flash-high".to_string(),
    ]);
    assert_eq!(hash1, hash2, "hash should be order-independent");
}

#[test]
fn should_detect_stale_matrix_when_mandatory_personas_missing() {
    let mut incomplete_matrix = PersonaMatrix::default();
    incomplete_matrix.assignments.insert(
        "smith".to_string(),
        PersonaModelConfig {
            model: "gemini-3.7-flash".to_string(),
            effort: "medium".to_string(),
        },
    );
    assert!(!has_all_mandatory_personas(&incomplete_matrix));
    assert!(is_matrix_stale(
        &incomplete_matrix,
        "Gemini Models\tWeekly Limit Remaining\t80%\t2026-08-26T21:04:52Z"
    ));
}

#[test]
fn should_detect_stale_matrix_when_assigned_model_disappears_or_catalog_changes() {
    let matrix = create_test_matrix(true);
    let catalog_current = vec![
        "gemini-3.7-flash".to_string(),
        "claude-sonnet-4-6".to_string(),
    ];
    assert!(!is_matrix_stale_against_catalog(&matrix, &catalog_current));

    let catalog_deprecated = vec!["gemini-3.7-flash".to_string()];
    assert!(is_matrix_stale_against_catalog(
        &matrix,
        &catalog_deprecated
    ));

    let mut matrix_with_hash = matrix.clone();
    matrix_with_hash.catalog_hash = Some(compute_catalog_hash(&catalog_current));
    assert!(!is_matrix_stale_against_catalog(
        &matrix_with_hash,
        &catalog_current
    ));

    let catalog_extended = vec![
        "gemini-3.7-flash".to_string(),
        "claude-sonnet-4-6".to_string(),
        "gpt-5".to_string(),
    ];
    assert!(is_matrix_stale_against_catalog(
        &matrix_with_hash,
        &catalog_extended
    ));
}

#[test]
fn should_evaluate_is_matrix_stale_correctly() {
    let active_matrix = create_test_matrix(true);
    let usage_both_available = "Gemini Models\tWeekly Limit Remaining\t50%\t2026-08-26T21:04:52Z\nClaude and GPT models\tWeekly Limit Remaining\t50%\t2026-08-26T21:04:52Z";
    assert!(!is_matrix_stale(&active_matrix, usage_both_available));

    let usage_claude_exhausted = "Gemini Models\tWeekly Limit Remaining\t50%\t2026-08-26T21:04:52Z\nClaude and GPT models\tWeekly Limit Remaining\t0%\t2026-08-26T21:04:52Z";
    assert!(is_matrix_stale(&active_matrix, usage_claude_exhausted));

    let inactive_matrix = create_test_matrix(false);

    assert!(is_matrix_stale(&inactive_matrix, usage_both_available));
    assert!(!is_matrix_stale(&inactive_matrix, usage_claude_exhausted));
}

#[test]
fn should_reclassify_matrix_when_adversarial_recovery_is_possible() {
    let temp_dir = tempfile::tempdir().unwrap();
    let initial_matrix = create_test_matrix(false);
    initial_matrix.write_to_file(temp_dir.path()).unwrap();

    let mock = MockProvider {
        usage: Some("Gemini Models\tWeekly Limit Remaining\t50%\t2026-08-26T21:04:52Z\nClaude and GPT models\tWeekly Limit Remaining\t50%\t2026-08-26T21:04:52Z".to_string()),
        models: Some("gemini-3.7-flash   Gemini Flash\nclaude-sonnet-4-6   Claude Sonnet".to_string()),
        ai_response: Some(r#"{"assignments":{"smith":{"model":"gemini-3.7-flash","effort":"medium"},"inspector":{"model":"claude-sonnet-4-6","effort":"high"},"auditor":{"model":"claude-sonnet-4-6","effort":"high"},"chief":{"model":"claude-sonnet-4-6","effort":"high"},"analyst":{"model":"gemini-3.7-flash","effort":"high"},"planner":{"model":"gemini-3.7-flash","effort":"high"},"foreman":{"model":"gemini-3.7-flash","effort":"medium"},"integrator":{"model":"gemini-3.7-flash","effort":"medium"}},"adversarial_pairing_active":true}"#.to_string()),
    };

    let updated = resolve_or_reclassify_matrix(temp_dir.path(), "agy", &mock);
    assert!(updated.adversarial_pairing_active);
    assert_eq!(updated.get("inspector").unwrap().model, "claude-sonnet-4-6");
    assert!(updated.catalog_hash.is_some());
}

#[test]
fn should_reclassify_matrix_when_assigned_model_missing_from_catalog() {
    let temp_dir = tempfile::tempdir().unwrap();
    let initial_matrix = create_test_matrix(true);
    initial_matrix.write_to_file(temp_dir.path()).unwrap();

    let mock = MockProvider {
        usage: Some("Gemini Models\tWeekly Limit Remaining\t80%\t2026-08-26T21:04:52Z".to_string()),
        models: Some("gemini-3.7-flash   Gemini Flash".to_string()),
        ai_response: Some(r#"{"assignments":{"smith":{"model":"gemini-3.7-flash","effort":"medium"},"inspector":{"model":"gemini-3.7-flash","effort":"high"},"auditor":{"model":"gemini-3.7-flash","effort":"high"},"chief":{"model":"gemini-3.7-flash","effort":"high"},"analyst":{"model":"gemini-3.7-flash","effort":"high"},"planner":{"model":"gemini-3.7-flash","effort":"high"},"foreman":{"model":"gemini-3.7-flash","effort":"medium"},"integrator":{"model":"gemini-3.7-flash","effort":"medium"}},"adversarial_pairing_active":false}"#.to_string()),
    };

    let updated = resolve_or_reclassify_matrix(temp_dir.path(), "agy", &mock);
    assert_eq!(updated.get("inspector").unwrap().model, "gemini-3.7-flash");
    assert!(!updated.adversarial_pairing_active);
}

#[test]
fn should_reclassify_matrix_when_catalog_hash_drift_detected() {
    let temp_dir = tempfile::tempdir().unwrap();
    let mut initial_matrix = create_test_matrix(false);
    initial_matrix.catalog_hash = Some(compute_catalog_hash(&["gemini-3.7-flash".to_string()]));
    initial_matrix.write_to_file(temp_dir.path()).unwrap();

    let mock = MockProvider {
        usage: Some("Gemini Models\tWeekly Limit Remaining\t80%\t2026-08-26T21:04:52Z\nClaude and GPT models\tWeekly Limit Remaining\t80%\t2026-08-26T21:04:52Z".to_string()),
        models: Some("gemini-3.7-flash   Gemini Flash\nclaude-opus-4-6   Claude Opus".to_string()),
        ai_response: Some(r#"{"assignments":{"smith":{"model":"gemini-3.7-flash","effort":"medium"},"inspector":{"model":"claude-opus-4-6","effort":"high"},"auditor":{"model":"claude-opus-4-6","effort":"high"},"chief":{"model":"claude-opus-4-6","effort":"high"},"analyst":{"model":"gemini-3.7-flash","effort":"high"},"planner":{"model":"gemini-3.7-flash","effort":"high"},"foreman":{"model":"gemini-3.7-flash","effort":"medium"},"integrator":{"model":"gemini-3.7-flash","effort":"medium"}},"adversarial_pairing_active":true}"#.to_string()),
    };

    let updated = resolve_or_reclassify_matrix(temp_dir.path(), "agy", &mock);
    assert_eq!(updated.get("inspector").unwrap().model, "claude-opus-4-6");
    assert!(updated.adversarial_pairing_active);
}

mod when_parsing_reset_time_epochs {
    use super::*;

    #[test]
    fn should_parse_iso8601_utc_and_offset_timestamps() {
        assert_eq!(
            parse_reset_time_epoch("2026-08-18T20:37:06Z"),
            Some(1787085426)
        );
        assert_eq!(
            parse_reset_time_epoch("2026-08-18T22:37:06+02:00"),
            Some(1787085426)
        );
    }

    #[test]
    fn should_parse_unix_epoch_integer_strings() {
        assert_eq!(parse_reset_time_epoch("1787085426"), Some(1787085426));
    }

    #[test]
    fn should_return_none_for_invalid_time_strings() {
        assert_eq!(parse_reset_time_epoch("invalid-time"), None);
        assert_eq!(parse_reset_time_epoch(""), None);
    }
}

mod when_computing_next_earliest_reset {
    use super::*;

    #[test]
    fn should_find_minimum_reset_timestamp_across_quotas() {
        let quotas = vec![
            ModelQuotaInfo {
                category: "Gemini Models".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(50),
                is_exhausted: false,
                reset_time: Some("2026-08-18T20:37:06Z".to_string()),
            },
            ModelQuotaInfo {
                category: "Claude and GPT models".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(0),
                is_exhausted: true,
                reset_time: Some("2026-08-18T22:37:06Z".to_string()),
            },
            ModelQuotaInfo {
                category: "Gemini 4 Argon".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(0),
                is_exhausted: true,
                reset_time: None,
            },
        ];
        assert_eq!(compute_next_earliest_reset(&quotas), Some(1787085426));
    }
}

mod when_persisting_quota_cache {
    use super::*;

    #[test]
    fn should_write_and_read_back_quota_cache_roundtrip() {
        let temp_dir = tempfile::tempdir().unwrap();
        let quotas = vec![ModelQuotaInfo {
            category: "Gemini Models".to_string(),
            limit_type: "Weekly".to_string(),
            percentage_remaining: Some(75),
            is_exhausted: false,
            reset_time: Some("2026-08-18T20:37:06Z".to_string()),
        }];
        let cache = QuotaCache::new(1787080000, quotas);

        cache.write_to_file(temp_dir.path()).unwrap();
        let loaded = QuotaCache::read_from_file(temp_dir.path()).expect("cache must load");

        assert_eq!(loaded, cache);
    }

    #[test]
    fn should_return_none_when_cache_file_does_not_exist() {
        let temp_dir = tempfile::tempdir().unwrap();
        assert!(QuotaCache::read_from_file(temp_dir.path()).is_none());
    }

    #[test]
    fn should_return_none_when_cache_file_contains_invalid_json() {
        let temp_dir = tempfile::tempdir().unwrap();
        crate::fs_utils::write_raw_file(
            &temp_dir.path().join("quota_cache.json"),
            "{ invalid json",
        )
        .unwrap();
        assert!(QuotaCache::read_from_file(temp_dir.path()).is_none());
    }

    #[test]
    fn should_create_parent_directory_if_missing_on_write() {
        let temp_dir = tempfile::tempdir().unwrap();
        let nested_dir = temp_dir.path().join("nested").join("runtime");
        let cache = QuotaCache::default();

        assert!(!nested_dir.exists());
        cache.write_to_file(&nested_dir).unwrap();
        assert!(nested_dir.exists());
        assert!(nested_dir.join("quota_cache.json").exists());
    }
}

mod when_evaluating_quota_cache_staleness {
    use super::*;

    #[test]
    fn should_consider_empty_cache_stale() {
        let empty_cache = QuotaCache::default();
        assert!(is_quota_cache_stale(&empty_cache, 1000, 300));
        assert!(!are_all_quotas_exhausted(&empty_cache.quotas));
    }

    #[test]
    fn should_respect_ttl_and_reset_timestamp_invariants() {
        let quotas = vec![
            ModelQuotaInfo {
                category: "Gemini Models".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(50),
                is_exhausted: false,
                reset_time: Some("2026-08-18T20:37:06Z".to_string()),
            },
            ModelQuotaInfo {
                category: "Claude and GPT models".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(0),
                is_exhausted: true,
                reset_time: Some("2026-08-18T22:37:06Z".to_string()),
            },
        ];

        let cache = QuotaCache::new(1787080000, quotas);
        assert_eq!(cache.next_earliest_reset, Some(1787085426));

        assert!(!is_quota_cache_stale(&cache, 1787080100, 300));
        assert!(is_quota_cache_stale(&cache, 1787080350, 300));
        assert!(is_quota_cache_stale(&cache, 1787085426, 100000));
        assert!(is_quota_cache_stale(&cache, 1787085430, 100000));
    }

    #[test]
    fn should_evaluate_all_quotas_exhausted() {
        let partial_quotas = vec![
            ModelQuotaInfo {
                category: "Gemini Models".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(50),
                is_exhausted: false,
                reset_time: None,
            },
            ModelQuotaInfo {
                category: "Claude and GPT models".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(0),
                is_exhausted: true,
                reset_time: None,
            },
        ];
        assert!(!are_all_quotas_exhausted(&partial_quotas));

        let exhausted_quotas = vec![
            ModelQuotaInfo {
                category: "Gemini Models".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(0),
                is_exhausted: true,
                reset_time: None,
            },
            ModelQuotaInfo {
                category: "Claude and GPT models".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(0),
                is_exhausted: true,
                reset_time: None,
            },
        ];
        assert!(are_all_quotas_exhausted(&exhausted_quotas));
    }
}

mod when_evaluating_model_exhaustion {
    use super::*;

    #[test]
    fn should_isolate_gemini_4_argon_from_baseline_gemini_models() {
        let usage = vec![
            ModelQuotaInfo {
                category: "Gemini Models".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(50),
                is_exhausted: false,
                reset_time: None,
            },
            ModelQuotaInfo {
                category: "Gemini 4 Argon".to_string(),
                limit_type: "Weekly".to_string(),
                percentage_remaining: Some(0),
                is_exhausted: true,
                reset_time: None,
            },
        ];

        assert!(!is_model_exhausted("gemini-3.8-flash-medium", &usage));
        assert!(!is_model_exhausted("gemini-3.7-flash", &usage));
        assert!(is_model_exhausted("gemini-4-argon", &usage));
        assert!(is_model_exhausted("gemini-4-argon-preview", &usage));
    }

    #[test]
    fn should_isolate_version_specific_claude_and_gpt_tiers() {
        let claude_version_usage = vec![ModelQuotaInfo {
            category: "claude-opus-5-5".to_string(),
            limit_type: "Weekly".to_string(),
            percentage_remaining: Some(0),
            is_exhausted: true,
            reset_time: None,
        }];
        assert!(!is_model_exhausted(
            "claude-sonnet-5-5",
            &claude_version_usage
        ));
        assert!(!is_model_exhausted(
            "claude-opus-4-6",
            &claude_version_usage
        ));
        assert!(is_model_exhausted("claude-opus-5-5", &claude_version_usage));

        let gpt_version_usage = vec![ModelQuotaInfo {
            category: "gpt-oss-120b".to_string(),
            limit_type: "Weekly".to_string(),
            percentage_remaining: Some(0),
            is_exhausted: true,
            reset_time: None,
        }];
        assert!(!is_model_exhausted("gpt-4o", &gpt_version_usage));
        assert!(is_model_exhausted("gpt-oss-120b", &gpt_version_usage));
    }

    #[test]
    fn should_match_broad_quota_categories() {
        let broad_usage = vec![ModelQuotaInfo {
            category: "Claude and GPT models".to_string(),
            limit_type: "Weekly".to_string(),
            percentage_remaining: Some(0),
            is_exhausted: true,
            reset_time: None,
        }];
        assert!(is_model_exhausted("claude-sonnet-4-6", &broad_usage));
        assert!(is_model_exhausted("gpt-4o", &broad_usage));
        assert!(!is_model_exhausted("gemini-3.8-flash-medium", &broad_usage));
    }
}

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct AuditEntry {
    pub ts: u64,
    #[serde(default = "crate::registry::migration::default_schema_version")]
    pub schema_version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(rename = "type")]
    pub entry_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub global_id: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tool: String,
    #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
    pub params: serde_json::Value,
    #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
    pub res: serde_json::Value,
    #[serde(default, skip_serializing_if = "u64_is_zero")]
    pub dur_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

impl Default for AuditEntry {
    fn default() -> Self {
        Self {
            ts: 0,
            schema_version: crate::registry::migration::CURRENT_SCHEMA_VERSION,
            agent: None,
            entry_type: String::new(),
            global_id: None,
            tool: String::new(),
            params: serde_json::Value::Null,
            res: serde_json::Value::Null,
            dur_ms: 0,
            details: None,
            extra: std::collections::BTreeMap::new(),
        }
    }
}

fn u64_is_zero(v: &u64) -> bool {
    *v == 0
}

#[derive(Default, Debug, Clone)]
pub struct AuditFilter {
    pub global_id: Option<String>,
    pub agent: Option<String>,
    pub since_secs: Option<u64>,
}

impl AuditFilter {
    pub fn matches(&self, entry: &AuditEntry) -> bool {
        if self
            .global_id
            .as_ref()
            .is_some_and(|global_id| entry.global_id.as_deref() != Some(global_id))
        {
            return false;
        }
        if self
            .agent
            .as_ref()
            .is_some_and(|a| entry.agent.as_deref() != Some(a))
        {
            return false;
        }
        if self
            .since_secs
            .as_ref()
            .is_some_and(|since| entry.ts < *since)
        {
            return false;
        }
        true
    }
}

pub fn truncate_json(value: serde_json::Value, max_len: usize) -> serde_json::Value {
    match value {
        serde_json::Value::String(s) => {
            let char_count = s.chars().count();
            if char_count > max_len {
                let prefix_len = (max_len / 20).max(1);
                let suffix_len = (max_len / 20).max(1);

                if prefix_len + suffix_len < char_count {
                    let prefix: String = s.chars().take(prefix_len).collect();
                    let suffix: String = s.chars().skip(char_count - suffix_len).collect();
                    serde_json::Value::String(format!(
                        "{} ... [TRUNCATED {} characters] ... {}",
                        prefix,
                        char_count - (prefix_len + suffix_len),
                        suffix
                    ))
                } else {
                    serde_json::Value::String(s)
                }
            } else {
                serde_json::Value::String(s)
            }
        }
        serde_json::Value::Array(arr) => {
            serde_json::Value::Array(arr.into_iter().map(|v| truncate_json(v, max_len)).collect())
        }
        serde_json::Value::Object(obj) => serde_json::Value::Object(
            obj.into_iter()
                .map(|(k, v)| (k, truncate_json(v, max_len)))
                .collect(),
        ),
        _ => value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;

    mod when_truncating_json_values {
        use super::*;

        #[test]
        fn should_return_primitives_without_modification() {
            assert_eq!(
                truncate_json(serde_json::Value::Null, 10),
                serde_json::Value::Null
            );
            assert_eq!(truncate_json(json!(true), 10), json!(true));
            assert_eq!(truncate_json(json!(123), 10), json!(123));
            assert_eq!(truncate_json(json!(1.5), 10), json!(1.5));
        }

        #[test]
        fn should_handle_empty_arrays_and_objects() {
            assert_eq!(truncate_json(json!([]), 10), json!([]));
            assert_eq!(truncate_json(json!({}), 10), json!({}));
        }

        #[test]
        fn should_preserve_content_at_exact_length_boundaries() {
            let val = json!("AB");
            assert_eq!(truncate_json(val, 1), json!("AB"));

            let val2 = json!("ABC");
            assert_eq!(truncate_json(val2, 3), json!("ABC"));
        }

        #[test]
        fn should_recursively_truncate_nested_arrays_and_objects() {
            let val = json!({
                "a": "very long string",
                "b": [1, 2, "another long string"]
            });
            let truncated = truncate_json(val, 5);
            assert!(truncated["a"].as_str().unwrap().contains("TRUNCATED"));
            assert_eq!(truncated["b"][0], json!(1));
            assert!(truncated["b"][2].as_str().unwrap().contains("TRUNCATED"));
        }

        #[test]
        fn should_handle_long_unicode_strings_and_emojis() {
            let emoji_str = "🚀".repeat(100);
            let val = serde_json::Value::String(emoji_str);
            let truncated = truncate_json(val, 20);
            let s = truncated.as_str().unwrap();
            assert!(s.contains("TRUNCATED"));
        }

        #[test]
        fn should_correctly_truncate_strings_across_various_lengths() {
            for max_len in 0..10 {
                for len in 0..20 {
                    let s = "A".repeat(len);
                    let val = serde_json::Value::String(s.clone());
                    let truncated = truncate_json(val, max_len);
                    let truncated_str = truncated.as_str().unwrap();

                    let char_count = len;
                    if char_count <= max_len {
                        assert_eq!(truncated_str, &s);
                    } else {
                        let prefix_len = (max_len / 20).max(1);
                        let suffix_len = (max_len / 20).max(1);

                        if prefix_len + suffix_len < char_count {
                            let expected_prefix = &s[..prefix_len];
                            let expected_suffix = &s[char_count - suffix_len..];
                            let expected_middle = format!(
                                " ... [TRUNCATED {} characters] ... ",
                                char_count - (prefix_len + suffix_len)
                            );
                            let expected_full = format!(
                                "{}{}{}",
                                expected_prefix, expected_middle, expected_suffix
                            );
                            assert_eq!(truncated_str, &expected_full);
                        } else {
                            assert_eq!(truncated_str, &s);
                        }
                    }
                }
            }
        }
    }

    mod when_creating_default_audit_entries {
        use super::*;

        #[test]
        fn should_initialize_fields_to_sensible_defaults() {
            let entry = AuditEntry::default();
            assert_eq!(entry.ts, 0);
            assert_eq!(entry.tool, "");
            assert!(entry.global_id.is_none());
            assert!(entry.agent.is_none());
        }
    }

    mod when_filtering_audit_entries {
        use super::*;

        #[test]
        fn should_exhaustively_match_against_configured_filter_rules() {
            let entry = AuditEntry {
                ts: 100,
                tool: "t".to_string(),
                entry_type: "TOOL".to_string(),
                params: json!({}),
                res: json!({}),
                dur_ms: 0,
                global_id: Some("S1-B1-T1".to_string()),
                agent: Some("SMITH".to_string()),
                ..Default::default()
            };

            // All match
            assert!(
                AuditFilter {
                    global_id: Some("S1-B1-T1".to_string()),
                    agent: Some("SMITH".to_string()),
                    since_secs: None,
                }
                .matches(&entry)
            );

            // Global mismatch
            assert!(
                !AuditFilter {
                    global_id: Some("S1-B1-T2".to_string()),
                    since_secs: None,
                    ..Default::default()
                }
                .matches(&entry)
            );

            // Caller mismatch
            assert!(
                !AuditFilter {
                    agent: Some("AUDITOR".to_string()),
                    since_secs: None,
                    ..Default::default()
                }
                .matches(&entry)
            );

            // Since_secs mismatch (Future)
            assert!(
                !AuditFilter {
                    since_secs: Some(entry.ts + 1),
                    ..Default::default()
                }
                .matches(&entry)
            );

            // Since_secs match (Past)
            assert!(
                AuditFilter {
                    since_secs: Some(entry.ts - 1),
                    ..Default::default()
                }
                .matches(&entry)
            );

            // Since_secs match (Exact)
            assert!(
                AuditFilter {
                    since_secs: Some(entry.ts),
                    ..Default::default()
                }
                .matches(&entry)
            );

            // Entry has None, filter has Some
            let entry_none = AuditEntry::default();
            assert!(
                !AuditFilter {
                    global_id: Some("S1-B1-T1".to_string()),
                    since_secs: None,
                    ..Default::default()
                }
                .matches(&entry_none)
            );
            assert!(
                !AuditFilter {
                    agent: Some("SMITH".to_string()),
                    since_secs: None,
                    ..Default::default()
                }
                .matches(&entry_none)
            );
        }
    }

    proptest! {
        #[test]
        fn prop_filter_consistency(
            global_id in any::<Option<String>>(),
            caller in any::<Option<String>>(),
            entry_global_id in any::<Option<String>>(),
            entry_caller in any::<Option<String>>()
        ) {
            let entry = AuditEntry {
                ts: 0,
                tool: "test".to_string(),
                entry_type: "TOOL".to_string(),
                params: json!({}),
                res: json!({}),
                dur_ms: 0,
                global_id: entry_global_id.clone(),
                agent: entry_caller.clone(),
                ..Default::default()
            };

            let filter = AuditFilter {
                global_id: global_id.clone(),
                agent: caller.clone(),
                since_secs: None,
            };

            let result = filter.matches(&entry);

            // Manual verification of the logic
            let mut expected = true;
            if global_id.as_ref().is_some_and(|global_id| entry_global_id.as_deref() != Some(global_id)) {
                expected = false;
            }
            if caller.as_ref().is_some_and(|c| entry_caller.as_deref() != Some(c)) {
                expected = false;
            }

            prop_assert_eq!(result, expected);
        }

        #[test]
        fn prop_truncate_json_no_panic(
            s in "\\PC*", // any unicode string
            max_len in 0..100usize
        ) {
            let val = serde_json::Value::String(s.clone());
            let truncated = truncate_json(val, max_len);
            let truncated_str = truncated.as_str().unwrap();

            let char_count = s.chars().count();
            if char_count <= max_len {
                prop_assert_eq!(truncated_str, &s);
            } else {
                let prefix_len = (max_len / 20).max(1);
                let suffix_len = (max_len / 20).max(1);

                if prefix_len + suffix_len < char_count {
                    let expected_prefix: String = s.chars().take(prefix_len).collect();
                    let expected_suffix: String = s.chars().skip(char_count - suffix_len).collect();
                    let expected_middle = format!(
                        " ... [TRUNCATED {} characters] ... ",
                        char_count - (prefix_len + suffix_len)
                    );
                    let expected_full = format!("{}{}{}", expected_prefix, expected_middle, expected_suffix);
                    prop_assert_eq!(truncated_str, &expected_full);
                } else {
                    prop_assert_eq!(truncated_str, &s);
                }
            }
        }
    }
}

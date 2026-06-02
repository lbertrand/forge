use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct AuditEntry {
    pub timestamp_secs: u64,
    pub tool: String,
    pub parameters: serde_json::Value,
    pub result: serde_json::Value,
    pub duration_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub global_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requirement_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caller: Option<String>,
}

#[derive(Default, Debug, Clone)]
pub struct AuditFilter {
    pub global_id: Option<String>,
    pub requirement_id: Option<String>,
    pub caller: Option<String>,
    pub since_secs: Option<u64>,
}

impl AuditFilter {
    pub fn matches(&self, entry: &AuditEntry) -> bool {
        if self
            .global_id
            .as_ref()
            .is_some_and(|gid| entry.global_id.as_deref() != Some(gid))
        {
            return false;
        }
        if self
            .requirement_id
            .as_ref()
            .is_some_and(|rid| entry.requirement_id.as_deref() != Some(rid))
        {
            return false;
        }
        if self
            .caller
            .as_ref()
            .is_some_and(|c| entry.caller.as_deref() != Some(c))
        {
            return false;
        }
        if self
            .since_secs
            .as_ref()
            .is_some_and(|since| entry.timestamp_secs < *since)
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

    #[test]
    fn test_truncate_json_primitive() {
        assert_eq!(
            truncate_json(serde_json::Value::Null, 10),
            serde_json::Value::Null
        );
        assert_eq!(
            truncate_json(serde_json::json!(true), 10),
            serde_json::json!(true)
        );
        assert_eq!(
            truncate_json(serde_json::json!(123), 10),
            serde_json::json!(123)
        );
    }

    #[test]
    fn test_truncate_json_empty_collections() {
        assert_eq!(
            truncate_json(serde_json::json!([]), 10),
            serde_json::json!([])
        );
        assert_eq!(
            truncate_json(serde_json::json!({}), 10),
            serde_json::json!({})
        );
    }

    #[test]
    fn test_truncate_json_boundary_cases() {
        // char_count > max_len BUT prefix_len + suffix_len >= char_count
        // max_len = 1, char_count = 2.
        // prefix_len = (1/20).max(1) = 1.
        // suffix_len = (1/20).max(1) = 1.
        // prefix_len + suffix_len = 2. 2 < 2 is false.
        let val = serde_json::json!("AB");
        assert_eq!(truncate_json(val, 1), serde_json::json!("AB"));

        // char_count == max_len
        let val2 = serde_json::json!("ABC");
        assert_eq!(truncate_json(val2, 3), serde_json::json!("ABC"));
    }

    #[test]
    fn test_truncate_json() {
        let large_string = "a".repeat(100);
        let value = serde_json::json!({
            "short": "ok",
            "long": large_string,
            "nested": {
                "list": ["small", "a".repeat(100)]
            }
        });

        let truncated = truncate_json(value, 50);
        let obj = truncated.as_object().unwrap();
        assert_eq!(obj.get("short").unwrap().as_str().unwrap(), "ok");
        assert!(
            obj.get("long")
                .unwrap()
                .as_str()
                .unwrap()
                .contains("TRUNCATED")
        );
        let nested = obj.get("nested").unwrap().as_object().unwrap();
        let list = nested.get("list").unwrap().as_array().unwrap();
        assert_eq!(list[0].as_str().unwrap(), "small");
        assert!(list[1].as_str().unwrap().contains("TRUNCATED"));
    }

    #[test]
    fn test_audit_entry_default() {
        let entry = AuditEntry::default();
        assert_eq!(entry.timestamp_secs, 0);
        assert_eq!(entry.tool, "");
        assert!(entry.global_id.is_none());
        assert!(entry.requirement_id.is_none());
        assert!(entry.caller.is_none());
    }

    #[test]
    fn test_filter_matching_exhaustive() {
        let entry = AuditEntry {
            timestamp_secs: 100,
            tool: "t".to_string(),
            parameters: serde_json::json!({}),
            result: serde_json::json!({}),
            duration_ms: 0,
            global_id: Some("S1-B1-T1".to_string()),
            requirement_id: Some("RE-01".to_string()),
            caller: Some("SMITH".to_string()),
        };

        // All match
        assert!(
            AuditFilter {
                global_id: Some("S1-B1-T1".to_string()),
                requirement_id: Some("RE-01".to_string()),
                caller: Some("SMITH".to_string()),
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

        // Requirement mismatch
        assert!(
            !AuditFilter {
                requirement_id: Some("RE-02".to_string()),
                since_secs: None,
                ..Default::default()
            }
            .matches(&entry)
        );

        // Caller mismatch
        assert!(
            !AuditFilter {
                caller: Some("AUDITOR".to_string()),
                since_secs: None,
                ..Default::default()
            }
            .matches(&entry)
        );

        // Partial filter matches
        assert!(
            AuditFilter {
                global_id: Some("S1-B1-T1".to_string()),
                since_secs: None,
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
                requirement_id: Some("RE-01".to_string()),
                since_secs: None,
                ..Default::default()
            }
            .matches(&entry_none)
        );
        assert!(
            !AuditFilter {
                caller: Some("SMITH".to_string()),
                since_secs: None,
                ..Default::default()
            }
            .matches(&entry_none)
        );
    }

    #[test]
    fn test_truncate_json_not_string() {
        assert_eq!(
            truncate_json(serde_json::json!(123), 10),
            serde_json::json!(123)
        );
    }

    proptest! {
        #[test]
        fn prop_filter_consistency(
            global_id in any::<Option<String>>(),
            req_id in any::<Option<String>>(),
            caller in any::<Option<String>>(),
            entry_global_id in any::<Option<String>>(),
            entry_req_id in any::<Option<String>>(),
            entry_caller in any::<Option<String>>()
        ) {
            let entry = AuditEntry {
                timestamp_secs: 0,
                tool: "test".to_string(),
                parameters: serde_json::json!({}),
                result: serde_json::json!({}),
                duration_ms: 0,
                global_id: entry_global_id.clone(),
                requirement_id: entry_req_id.clone(),
                caller: entry_caller.clone(),
            };

            let filter = AuditFilter {
                global_id: global_id.clone(),
                requirement_id: req_id.clone(),
                caller: caller.clone(),
                since_secs: None,
            };

            let result = filter.matches(&entry);

            // Manual verification of the logic
            let mut expected = true;
            if global_id.as_ref().is_some_and(|gid| entry_global_id.as_deref() != Some(gid)) {
                expected = false;
            }
            if req_id.as_ref().is_some_and(|rid| entry_req_id.as_deref() != Some(rid)) {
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

    #[test]
    fn test_truncate_json_with_unicode() {
        let emoji_str = "🚀".repeat(100);
        let val = serde_json::Value::String(emoji_str);
        let truncated = truncate_json(val, 20);
        let s = truncated.as_str().unwrap();
        assert!(s.contains("TRUNCATED"));
    }

    #[test]
    fn test_truncate_json_small_bounds() {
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
                        let expected_full =
                            format!("{}{}{}", expected_prefix, expected_middle, expected_suffix);
                        assert_eq!(truncated_str, &expected_full);
                    } else {
                        assert_eq!(truncated_str, &s);
                    }
                }
            }
        }
    }
}

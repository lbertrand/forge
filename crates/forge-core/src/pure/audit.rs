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
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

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
    fn test_filter_matching() {
        let entry = AuditEntry {
            timestamp_secs: 100,
            tool: "t".to_string(),
            parameters: serde_json::json!({}),
            result: serde_json::json!({}),
            duration_ms: 0,
            global_id: Some("S0001-B001-T01".to_string()),
            requirement_id: Some("RE-01".to_string()),
            caller: Some("SMITH".to_string()),
        };

        let filter = AuditFilter {
            global_id: Some("S0001-B001-T01".to_string()),
            requirement_id: Some("RE-01".to_string()),
            caller: Some("SMITH".to_string()),
        };
        assert!(filter.matches(&entry));

        let filter_wrong_caller = AuditFilter {
            global_id: Some("S0001-B001-T01".to_string()),
            requirement_id: Some("RE-01".to_string()),
            caller: Some("AUDITOR".to_string()),
        };
        assert!(!filter_wrong_caller.matches(&entry));

        let filter_none = AuditFilter::default();
        assert!(filter_none.matches(&entry));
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
    }
}

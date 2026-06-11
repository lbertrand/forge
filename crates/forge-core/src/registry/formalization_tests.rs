#[cfg(test)]
mod formalization_tests {
    use crate::registry::manifest::Manifest;
    use crate::registry::pulse::{TaskPulse, FindingLogEntry};
    use crate::registry::crisis::Crisis;
    use crate::registry::migration::CURRENT_SCHEMA_VERSION;
    use serde_json::json;

    #[test]
    fn test_durable_structs_default_schema_version() {
        assert_eq!(Manifest::default().schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(TaskPulse::default().schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(FindingLogEntry::default().schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(Crisis::default().schema_version, CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn test_serialization_includes_schema_version() {
        let structs: Vec<serde_json::Value> = vec![
            serde_json::to_value(Manifest::default()).unwrap(),
            serde_json::to_value(TaskPulse::default()).unwrap(),
            serde_json::to_value(FindingLogEntry::default()).unwrap(),
            serde_json::to_value(Crisis::default()).unwrap(),
        ];

        for json in structs {
            assert_eq!(json["schema_version"], CURRENT_SCHEMA_VERSION);
        }
    }

    #[test]
    fn test_deserialization_populates_default_schema_version() {
        // Test FindingLogEntry specifically as it's often used in JSONL
        let json = json!({
            "ts": 123456789,
            "agent": "SMITH",
            "type": "VERDICT",
            "details": "Test"
        });
        let entry: FindingLogEntry = serde_json::from_value(json).unwrap();
        assert_eq!(entry.schema_version, CURRENT_SCHEMA_VERSION);

        // Test Crisis
        let json = json!({
            "gid": "S1-B1-T1",
            "status": "STUCK",
            "failure_count": 0,
            "title": "Test",
            "dependency_analysis": {
                "depends_on": [],
                "blocks": []
            },
            "error_history": []
        });
        let crisis: Crisis = serde_json::from_value(json).unwrap();
        assert_eq!(crisis.schema_version, CURRENT_SCHEMA_VERSION);
    }
}

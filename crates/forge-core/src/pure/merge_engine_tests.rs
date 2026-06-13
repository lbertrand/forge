use super::merge_engine::*;
use json_patch::PatchOperation;
use serde_json::{Value, json};

mod when_appending_tasks_concurrently_to_the_same_array {
    use super::*;

    #[test]
    fn both_tasks_are_merged_without_conflict() {
        let base = json!({
            "specifications": [
                {
                    "id": "S0001",
                    "blueprints": [
                        {
                            "id": "B001",
                            "tasks": []
                        }
                    ]
                }
            ]
        });

        let local = json!({
            "specifications": [
                {
                    "id": "S0001",
                    "blueprints": [
                        {
                            "id": "B001",
                            "tasks": [{"id": "T01"}]
                        }
                    ]
                }
            ]
        });

        let remote = json!({
            "specifications": [
                {
                    "id": "S0001",
                    "blueprints": [
                        {
                            "id": "B001",
                            "tasks": [{"id": "T02"}]
                        }
                    ]
                }
            ]
        });

        let merged = SemanticMergeEngine::resolve(&base, &local, &remote).expect("Should merge");

        let tasks = &merged["specifications"][0]["blueprints"][0]["tasks"];
        assert!(tasks.as_array().unwrap().iter().any(|t| t["id"] == "T01"));
        assert!(tasks.as_array().unwrap().iter().any(|t| t["id"] == "T02"));
    }
}

mod when_tasks_have_conflicting_statuses {
    use super::*;

    #[test]
    fn resolve_returns_merge_conflict_error() {
        let base = json!({
            "tasks": [{"id": "T01", "status": "READY"}]
        });

        let local = json!({
            "tasks": [{"id": "T01", "status": "COMPLETED"}]
        });

        let remote = json!({
            "tasks": [{"id": "T01", "status": "STUCK"}]
        });

        let result = SemanticMergeEngine::resolve(&base, &local, &remote);
        assert!(result.unwrap_err().to_string().contains("Conflict"));
    }
}

mod when_identical_changes_are_made_concurrently {
    use super::*;

    #[test]
    fn resolve_merges_without_conflict() {
        let base = json!({"a": 1});
        let local = json!({"a": 2});
        let remote = json!({"a": 2});

        let merged = SemanticMergeEngine::resolve(&base, &local, &remote).expect("Should merge");
        assert_eq!(merged["a"], 2);
    }
}

mod when_prefix_conflict_occurs {
    use super::*;

    #[test]
    fn resolve_returns_prefix_conflict_error() {
        let base = json!({"a": {"b": 1}});
        let local = json!({"a": 2}); // Modifies parent
        let remote = json!({"a": {"b": 3}}); // Modifies child

        let result = SemanticMergeEngine::resolve(&base, &local, &remote);
        assert!(result.unwrap_err().to_string().contains("<->"));
    }
}

mod when_evaluating_is_prefix {
    use super::*;

    #[test]
    fn edge_cases_are_correctly_classified() {
        assert!(!is_prefix("/a", "/a"));
        assert!(is_prefix("/a", "/a/b"));
        assert!(!is_prefix("/a", "/ab"));
        assert!(!is_prefix("/a/b", "/a/c"));
        assert!(is_prefix("/a", "/a/"));
        assert!(!is_prefix("/a/b", "/a"));
    }

    #[test]
    fn root_prefix_checks_are_correct() {
        assert!(is_prefix("/", "/a"));
        assert!(is_prefix("/", "/a/b"));
        assert!(!is_prefix("/a", "/"));
        assert!(!is_prefix("/", "/"));
    }

    #[test]
    fn comprehensive_checks_are_correct() {
        assert!(is_prefix("/a", "/a/b"));
        assert!(!is_prefix("/a", "/ab"));
        assert!(!is_prefix("/a", "/a"));
        assert!(is_prefix("/a/b", "/a/b/c"));
        assert!(!is_prefix("/a/b", "/a/c"));
    }
}

mod when_evaluating_is_array_index_path {
    use super::*;

    #[test]
    fn basic_edge_cases_are_correctly_evaluated() {
        let root = json!({"tasks": [{"id": "T1"}], "nested": {"arr": [1]}});
        assert!(is_array_index_path("/tasks/0", &root));
        assert!(is_array_index_path("/nested/arr/0", &root));
        assert!(!is_array_index_path("/tasks/id", &root));
        assert!(!is_array_index_path("/missing/0", &root));
        assert!(!is_array_index_path("", &root));
        assert!(!is_array_index_path("/tasks/0/extra", &root));
        assert!(!is_array_index_path("/tasks/1/extra", &root));
        assert!(!is_array_index_path("/nested/0", &root));
    }

    #[test]
    fn comprehensive_nested_arrays_are_correctly_evaluated() {
        let root = json!({"a": [{"b": [10, 20]}], "c": 1});
        assert!(is_array_index_path("/a/0", &root));
        assert!(is_array_index_path("/a/0/b/1", &root));
        assert!(is_array_index_path("/a/1", &root));
        assert!(is_array_index_path("/a/0/b/2", &root));
        assert!(is_array_index_path("/a/-", &root));
        assert!(!is_array_index_path("/a/0/b/3", &root));
        assert!(!is_array_index_path("/c/0", &root));
        assert!(!is_array_index_path("/d/0", &root));
        assert!(!is_array_index_path("/a/x/0", &root));
        assert!(!is_array_index_path("/a", &root));
        assert!(!is_array_index_path("/", &root));
    }

    #[test]
    fn resolution_failures_are_handled_correctly() {
        let root = json!({ "a": [1, 2], "b": { "c": 3 } });
        assert!(is_array_index_path("/a/2", &root));
        assert!(!is_array_index_path("/a/5", &root));
        assert!(!is_array_index_path("/missing/0", &root));
        assert!(!is_array_index_path("/a/0/extra", &root));
        assert!(!is_array_index_path("/b/c/0", &root));
    }
}

mod when_extracting_patch_operation_properties {
    use super::*;

    #[test]
    fn paths_are_resolved_for_all_variants() {
        let path = "/a".to_string();
        let ops = vec![
            PatchOperation::Add(
                serde_json::from_value(json!({ "path": path, "value": 1 })).unwrap(),
            ),
            PatchOperation::Remove(serde_json::from_value(json!({ "path": path })).unwrap()),
            PatchOperation::Replace(
                serde_json::from_value(json!({ "path": path, "value": 1 })).unwrap(),
            ),
            PatchOperation::Move(
                serde_json::from_value(json!({ "from": "/b", "path": path })).unwrap(),
            ),
            PatchOperation::Copy(
                serde_json::from_value(json!({ "from": "/b", "path": path })).unwrap(),
            ),
            PatchOperation::Test(
                serde_json::from_value(json!({ "path": path, "value": 1 })).unwrap(),
            ),
        ];
        for op in ops {
            assert_eq!(get_op_path(&op), "/a");
        }
    }

    #[test]
    fn values_are_resolved_for_all_variants() {
        let val = json!(1);
        let path = "/a".to_string();
        let add_op = PatchOperation::Add(
            serde_json::from_value(json!({ "path": path, "value": val })).unwrap(),
        );
        let replace_op = PatchOperation::Replace(
            serde_json::from_value(json!({ "path": path, "value": val })).unwrap(),
        );
        let test_op = PatchOperation::Test(
            serde_json::from_value(json!({ "path": path, "value": val })).unwrap(),
        );
        let remove_op =
            PatchOperation::Remove(serde_json::from_value(json!({ "path": path })).unwrap());
        let move_op = PatchOperation::Move(
            serde_json::from_value(json!({ "from": "/b", "path": path })).unwrap(),
        );
        let copy_op = PatchOperation::Copy(
            serde_json::from_value(json!({ "from": "/b", "path": path })).unwrap(),
        );

        assert_eq!(get_op_value(&add_op), &val);
        assert_eq!(get_op_value(&replace_op), &val);
        assert_eq!(get_op_value(&test_op), &val);
        assert_eq!(get_op_value(&remove_op), &Value::Null);
        assert_eq!(get_op_value(&move_op), &Value::Null);
        assert_eq!(get_op_value(&copy_op), &Value::Null);
    }

    #[test]
    fn values_for_move_and_copy_edge_cases_return_null() {
        let path = "/a".to_string();
        let move_op = PatchOperation::Move(
            serde_json::from_value(json!({ "from": "/b", "path": path })).unwrap(),
        );
        assert_eq!(get_op_value(&move_op), &Value::Null);
    }
}

mod when_formatting_merge_errors {
    use super::*;

    #[test]
    fn display_output_is_formatted_correctly() {
        let err = MergeError::MergeConflict {
            path: "/a".to_string(),
            local: Box::new(json!(1)),
            remote: Box::new(json!(2)),
        };
        let s = format!("{}", err);
        assert!(s.contains("Conflict at /a"));
        assert!(s.contains("local=1"));
        assert!(s.contains("remote=2"));

        let err2 = MergeError::PatchError("failed".to_string());
        assert_eq!(format!("{}", err2), "Patch error: failed");
    }

    #[test]
    fn debug_and_equality_implementations_are_consistent() {
        let err = MergeError::PatchError("fail".to_string());
        let err2 = MergeError::PatchError("fail".to_string());
        assert_eq!(err, err2);
        let _ = format!("{:?}", err);

        let conflict = MergeError::MergeConflict {
            path: "/a".to_string(),
            local: Box::new(json!(1)),
            remote: Box::new(json!(2)),
        };
        let conflict2 = MergeError::MergeConflict {
            path: "/a".to_string(),
            local: Box::new(json!(1)),
            remote: Box::new(json!(2)),
        };
        assert_eq!(conflict, conflict2);
        let _ = format!("{:?}", conflict);
        assert_ne!(err, conflict);
    }

    #[test]
    fn partial_equality_checks_are_correct() {
        let e1 = MergeError::PatchError("a".into());
        let e2 = MergeError::PatchError("b".into());
        assert_ne!(e1, e2);
        let c1 = MergeError::MergeConflict {
            path: "p".into(),
            local: Box::new(json!(1)),
            remote: Box::new(json!(2)),
        };
        let c2 = MergeError::MergeConflict {
            path: "p".into(),
            local: Box::new(json!(1)),
            remote: Box::new(json!(3)),
        };
        assert_ne!(c1, c2);
    }
}

mod when_merging_invalid_or_conflicting_states {
    use super::*;

    #[test]
    fn out_of_bounds_array_returns_patch_error() {
        let base = json!([1, 2, 3]);
        let local = json!([1, 2, 3, 4]);
        let remote = json!([1]);
        let result = SemanticMergeEngine::resolve(&base, &local, &remote);
        assert!(result.unwrap_err().to_string().contains("Patch error"));
    }

    #[test]
    fn prefix_conflict_in_reverse_returns_error() {
        let base = json!({"a": {"b": 1}});
        let local = json!({"a": {"b": 2}});
        let remote = json!({"a": 3});
        let result = SemanticMergeEngine::resolve(&base, &local, &remote);
        assert!(result.unwrap_err().to_string().contains("<->"));
    }

    #[test]
    fn prefix_overlap_conflict_returns_error() {
        let base = json!({
            "task": { "id": "T1", "meta": { "owner": "alice" } }
        });
        let local = json!({
            "task": { "id": "T1", "meta": { "owner": "bob" } }
        });
        let remote = json!({
            "task": { "id": "T1", "meta": "DELETED" }
        });

        let result = SemanticMergeEngine::resolve(&base, &local, &remote);
        assert!(result.is_err());
    }
}

mod when_performing_complex_merges_and_schema_validation {
    use super::*;
    use jsonschema::Validator;

    #[test]
    fn schema_integrity_is_preserved() {
        let schema = json!({
            "type": "object",
            "properties": {
                "tasks": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "id": { "type": "string" },
                            "status": { "enum": ["READY", "COMPLETED", "STUCK"] }
                        },
                        "required": ["id", "status"]
                    }
                }
            }
        });
        let validator = Validator::new(&schema).unwrap();
        let base = json!({"tasks": [{"id": "T1", "status": "READY"}]});
        let local =
            json!({"tasks": [{"id": "T1", "status": "READY"}, {"id": "T2", "status": "READY"}]});
        let remote = json!({"tasks": [{"id": "T1", "status": "COMPLETED"}]});
        let merged = SemanticMergeEngine::resolve(&base, &local, &remote).expect("Should merge");
        assert!(validator.is_valid(&merged));
    }

    #[test]
    fn concurrent_array_additions_are_resolved_correctly() {
        let base = json!({ "tasks": [ { "id": "T1" } ] });
        let local = json!({ "tasks": [ { "id": "T2" }, { "id": "T1" } ] });
        let remote = json!({ "tasks": [ { "id": "T1" }, { "id": "T3" } ] });

        let merged = SemanticMergeEngine::resolve(&base, &local, &remote)
            .expect("Should merge concurrent adds");
        let tasks = merged["tasks"].as_array().unwrap();
        assert_eq!(tasks.len(), 3);
    }

    #[test]
    fn concurrent_array_replace_conflict_returns_error() {
        let base = json!({ "tasks": [ { "id": "T1" } ] });
        let local = json!({ "tasks": [ { "id": "T2" } ] });
        let remote = json!({ "tasks": [ { "id": "T3" } ] });

        let result = SemanticMergeEngine::resolve(&base, &local, &remote);
        assert!(result.is_err());
    }

    #[test]
    fn concurrent_array_mixed_conflict_returns_error() {
        let base = json!({ "tasks": [ { "id": "T1" } ] });
        let local = json!({ "tasks": [ { "id": "T2" } ] });
        let remote = json!({ "tasks": [ { "id": "T3" }, { "id": "T1" } ] });

        let result = SemanticMergeEngine::resolve(&base, &local, &remote);
        assert!(result.is_err());
    }

    #[test]
    fn concurrent_array_replace_whole_element_conflict_returns_error() {
        let base = json!({ "tasks": [ { "id": "T1" } ] });
        let local = json!({ "tasks": [ "some_string" ] });
        let remote = json!({ "tasks": [ 42 ] });

        let result = SemanticMergeEngine::resolve(&base, &local, &remote);
        assert!(result.is_err());
    }

    #[test]
    fn concurrent_array_mixed_remove_replace_conflict_returns_error() {
        let base = json!({ "tasks": [ { "id": "T1" } ] });
        let local = json!({ "tasks": [] });
        let remote = json!({ "tasks": [ "some_string" ] });

        let result = SemanticMergeEngine::resolve(&base, &local, &remote);
        assert!(result.is_err());
    }

    #[test]
    fn concurrent_array_mixed_replace_add_conflict_returns_error() {
        let base = json!({ "tasks": [ "T1" ] });
        let local_rep = json!({ "tasks": [ "T3" ] });
        let remote_add = json!({ "tasks": [ "T2", "T1" ] });

        let result1 = SemanticMergeEngine::resolve(&base, &local_rep, &remote_add);
        assert!(result1.is_err());

        let result2 = SemanticMergeEngine::resolve(&base, &remote_add, &local_rep);
        assert!(result2.is_err());
    }

    #[test]
    fn object_simple_append_merges_without_conflict() {
        let base = json!({
            "tasks": {
                "T1": { "status": "COMPLETED" }
            }
        });
        let local = json!({
            "tasks": {
                "T1": { "status": "COMPLETED" },
                "T2": { "status": "READY" }
            }
        });
        let remote = json!({
            "tasks": {
                "T1": { "status": "COMPLETED" },
                "T3": { "status": "READY" }
            }
        });

        let merged = SemanticMergeEngine::resolve(&base, &local, &remote).unwrap();

        assert_eq!(merged["tasks"]["T1"]["status"], "COMPLETED");
        assert_eq!(merged["tasks"]["T2"]["status"], "READY");
        assert_eq!(merged["tasks"]["T3"]["status"], "READY");
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::Value;

    fn any_json_value() -> impl Strategy<Value = Value> {
        let leaf = prop_oneof![
            Just(Value::Null),
            any::<bool>().prop_map(Value::Bool),
            any::<i32>().prop_map(|n| Value::Number(n.into())),
            "[a-zA-Z0-9_-]{0,10}".prop_map(Value::String),
        ];
        leaf.prop_recursive(
            3,  // depth
            16, // max size
            5,  // max array/object size
            |inner| {
                prop_oneof![
                    prop::collection::vec(inner.clone(), 0..5).prop_map(Value::Array),
                    prop::collection::btree_map("[a-zA-Z0-9_-]{1,5}", inner, 0..5)
                        .prop_map(|m| Value::Object(m.into_iter().collect())),
                ]
            },
        )
    }

    proptest! {
        #[test]
        fn test_resolve_idempotency(val in any_json_value()) {
            let result = SemanticMergeEngine::resolve(&val, &val, &val).unwrap();
            assert_eq!(result, val);
        }

        #[test]
        fn test_resolve_left_identity(base in any_json_value(), remote in any_json_value()) {
            if let Ok(result) = SemanticMergeEngine::resolve(&base, &base, &remote) {
                assert_eq!(result, remote);
            }
        }

        #[test]
        fn test_resolve_right_identity(base in any_json_value(), local in any_json_value()) {
            if let Ok(result) = SemanticMergeEngine::resolve(&base, &local, &base) {
                assert_eq!(result, local);
            }
        }

        #[test]
        fn test_resolve_no_panic(base in any_json_value(), local in any_json_value(), remote in any_json_value()) {
            let _ = SemanticMergeEngine::resolve(&base, &local, &remote);
        }
    }
}

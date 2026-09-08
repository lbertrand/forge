use anyhow::Result;

/// Ensures the parent path exists for an RFC 6902 add/replace operation, creating
/// intermediate objects/arrays as needed so the subsequent patch application succeeds.
pub fn auto_vivify(data: &mut serde_json::Value, path: &str) {
    let mut current = data;
    let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return;
    }

    for i in 0..parts.len() - 1 {
        let part = parts[i];
        let next_part = parts[i + 1];

        if current.is_object() {
            if current.get(part).is_none() {
                let is_next_array_index = next_part == "-" || next_part.parse::<usize>().is_ok();
                if is_next_array_index {
                    current
                        .as_object_mut()
                        .unwrap()
                        .insert(part.to_string(), serde_json::json!([]));
                } else {
                    current
                        .as_object_mut()
                        .unwrap()
                        .insert(part.to_string(), serde_json::json!({}));
                }
            }
            current = current.get_mut(part).unwrap();
        } else if current.is_array() {
            if let Ok(idx) = part.parse::<usize>() {
                if let Some(val) = current.get_mut(idx) {
                    current = val;
                } else {
                    break;
                }
            } else {
                break;
            }
        } else {
            break;
        }
    }
}

/// Applies a legacy dot-notation field-level patch (e.g. `"context.status"`) to `data`,
/// creating intermediate objects as needed.
pub fn apply_nested_patch(
    data: &mut serde_json::Value,
    path: &str,
    value: serde_json::Value,
) -> Result<()> {
    let parts: Vec<&str> = path.split('.').collect();
    let mut current = data;

    for (i, part) in parts.iter().enumerate() {
        if i == parts.len() - 1 {
            // Last component: must be an object where we can insert/replace
            let obj = current.as_object_mut().ok_or_else(|| {
                anyhow::anyhow!("field_not_found: parent of {path} is not an object")
            })?;

            // We allow inserting new fields if they don't exist,
            // because they will be validated against the schema anyway.
            obj.insert(part.to_string(), value);
            return Ok(());
        }
        // Intermediate component: must be an object, create if missing
        if current.get(*part).is_none() {
            current
                .as_object_mut()
                .ok_or_else(|| {
                    anyhow::anyhow!(
                        "field_not_found: intermediate component {part} of {path} is not an object"
                    )
                })?
                .insert(part.to_string(), serde_json::json!({}));
        }

        current = current.get_mut(*part).ok_or_else(|| {
            anyhow::anyhow!(
                "field_not_found: intermediate component {part} of {path} not found after creation"
            )
        })?;
    }
    Ok(())
}

/// Normalizes a JSON patch input to handle LLM formatting quirks:
/// 1. If the patch itself is a string containing JSON, parse it.
/// 2. If the patch is an array containing stringified JSON objects (e.g., `["{\"op\": ...}"]`),
///    parse each string element into a JSON object.
#[must_use]
pub fn normalize_patch(patch: &serde_json::Value) -> serde_json::Value {
    let parsed_root = if let Some(s) = patch.as_str() {
        serde_json::from_str::<serde_json::Value>(s).unwrap_or_else(|_| patch.clone())
    } else {
        patch.clone()
    };

    if let Some(arr) = parsed_root.as_array() {
        let normalized: Vec<serde_json::Value> = arr
            .iter()
            .map(|item| {
                if let Some(s) = item.as_str() {
                    serde_json::from_str::<serde_json::Value>(s).unwrap_or_else(|_| item.clone())
                } else {
                    item.clone()
                }
            })
            .collect();
        serde_json::Value::Array(normalized)
    } else {
        parsed_root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    mod when_auto_vivifying {
        use super::*;

        #[test]
        fn should_create_intermediate_objects_for_a_missing_path() {
            let mut data = json!({});
            auto_vivify(&mut data, "/a/b/c");
            assert_eq!(data, json!({"a": {"b": {}}}));
        }

        #[test]
        fn should_create_an_array_when_the_next_segment_is_an_append_marker() {
            let mut data = json!({});
            auto_vivify(&mut data, "/items/-");
            assert_eq!(data, json!({"items": []}));
        }

        #[test]
        fn should_create_an_array_when_the_next_segment_is_a_numeric_index() {
            let mut data = json!({});
            auto_vivify(&mut data, "/items/0");
            assert_eq!(data, json!({"items": []}));
        }

        #[test]
        fn should_leave_existing_structure_untouched() {
            let mut data = json!({"a": {"b": "existing"}});
            auto_vivify(&mut data, "/a/b");
            assert_eq!(data, json!({"a": {"b": "existing"}}));
        }

        #[test]
        fn should_do_nothing_for_an_empty_path() {
            let mut data = json!({"a": 1});
            auto_vivify(&mut data, "");
            assert_eq!(data, json!({"a": 1}));
        }

        #[test]
        fn should_stop_descending_when_an_array_index_is_out_of_bounds() {
            let mut data = json!({"items": [1, 2]});
            auto_vivify(&mut data, "/items/5/x");
            assert_eq!(data, json!({"items": [1, 2]}));
        }
    }

    mod when_applying_a_nested_patch {
        use super::*;

        #[test]
        fn should_insert_a_top_level_field() {
            let mut data = json!({});
            apply_nested_patch(&mut data, "status", json!("READY")).unwrap();
            assert_eq!(data, json!({"status": "READY"}));
        }

        #[test]
        fn should_create_intermediate_objects_for_a_dotted_path() {
            let mut data = json!({});
            apply_nested_patch(&mut data, "context.status", json!("READY")).unwrap();
            assert_eq!(data, json!({"context": {"status": "READY"}}));
        }

        #[test]
        fn should_replace_an_existing_value() {
            let mut data = json!({"context": {"status": "PENDING"}});
            apply_nested_patch(&mut data, "context.status", json!("READY")).unwrap();
            assert_eq!(data, json!({"context": {"status": "READY"}}));
        }

        #[test]
        fn should_error_when_an_intermediate_component_is_not_an_object() {
            let mut data = json!({"context": "not-an-object"});
            let result = apply_nested_patch(&mut data, "context.status", json!("READY"));
            assert!(result.is_err());
            assert!(result.unwrap_err().to_string().contains("field_not_found"));
        }
    }

    mod when_normalizing_patch {
        use super::*;

        #[test]
        fn should_parse_stringified_json_elements_in_array() {
            let input = json!([
                r#"{"op": "replace", "path": "/context/current_step", "value": "TDD_START"}"#,
                {"op": "add", "path": "/context/notes", "value": "test"}
            ]);
            let expected = json!([
                {"op": "replace", "path": "/context/current_step", "value": "TDD_START"},
                {"op": "add", "path": "/context/notes", "value": "test"}
            ]);
            assert_eq!(normalize_patch(&input), expected);
        }

        #[test]
        fn should_parse_stringified_root_patch() {
            let input = json!(r#"[{"op": "replace", "path": "/context/status", "value": "PASS"}]"#);
            let expected = json!([
                {"op": "replace", "path": "/context/status", "value": "PASS"}
            ]);
            assert_eq!(normalize_patch(&input), expected);
        }

        #[test]
        fn should_preserve_standard_patches() {
            let standard_arr =
                json!([{"op": "replace", "path": "/context/status", "value": "PASS"}]);
            assert_eq!(normalize_patch(&standard_arr), standard_arr);

            let standard_obj = json!({"context.status": "READY"});
            assert_eq!(normalize_patch(&standard_obj), standard_obj);
        }
    }
}

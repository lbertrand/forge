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
                anyhow::anyhow!("field_not_found: parent of {} is not an object", path)
            })?;

            // We allow inserting new fields if they don't exist,
            // because they will be validated against the schema anyway.
            obj.insert(part.to_string(), value);
            return Ok(());
        } else {
            // Intermediate component: must be an object, create if missing
            if current.get(*part).is_none() {
                current
                    .as_object_mut()
                    .ok_or_else(|| {
                        anyhow::anyhow!(
                            "field_not_found: intermediate component {} of {} is not an object",
                            part,
                            path
                        )
                    })?
                    .insert(part.to_string(), serde_json::json!({}));
            }

            current = current.get_mut(*part).ok_or_else(|| {
                anyhow::anyhow!(
                    "field_not_found: intermediate component {} of {} not found after creation",
                    part,
                    path
                )
            })?;
        }
    }
    Ok(())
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
}

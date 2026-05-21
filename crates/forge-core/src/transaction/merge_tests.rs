use crate::pure::merge_engine::SemanticMergeEngine;
use serde_json::json;

#[test]
fn test_merge_simple_append() {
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

#[test]
fn test_merge_concurrent_task_additions() {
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
                        "tasks": [
                            { "id": "T01", "status": "COMPLETED" }
                        ]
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
                        "tasks": [
                            { "id": "T02", "status": "READY" }
                        ]
                    }
                ]
            }
        ]
    });

    let merged = SemanticMergeEngine::resolve(&base, &local, &remote).unwrap();
    let tasks = &merged["specifications"][0]["blueprints"][0]["tasks"];

    assert_eq!(tasks.as_array().unwrap().len(), 2);
    // Note: order depends on which patch is applied to which.
    // Here we apply Local patch to Remote.
    // Local patch is "add T01 at index 0".
    // Remote already has T02 at index 0.
    // So T01 is added at 0, pushing T02 to 1.
    assert_eq!(tasks[0]["id"], "T01");
    assert_eq!(tasks[1]["id"], "T02");
}

#[test]
fn test_merge_identical_concurrent_changes() {
    let base = json!({ "count": 1 });
    let local = json!({ "count": 2 });
    let remote = json!({ "count": 2 });

    let merged = SemanticMergeEngine::resolve(&base, &local, &remote).unwrap();
    assert_eq!(merged["count"], 2);
}

#[test]
fn test_merge_prefix_overlap_conflict() {
    let base = json!({
        "task": { "id": "T1", "meta": { "owner": "alice" } }
    });
    let local = json!({
        "task": { "id": "T1", "meta": { "owner": "bob" } }
    });
    let remote = json!({
        "task": { "id": "T1", "meta": "DELETED" }
    });

    // Local changes meta.owner, Remote changes meta itself.
    let result = SemanticMergeEngine::resolve(&base, &local, &remote);
    assert!(result.is_err(), "Should detect prefix overlap conflict");
}

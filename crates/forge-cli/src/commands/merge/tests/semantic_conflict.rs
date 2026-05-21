use super::*;

#[tokio::test]
async fn test_semantic_manifest_merge_conflict() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().join("repo");
    fs::create_dir_all(&path).unwrap();

    setup_git_repo(&path);

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    // 1. Initial manifest
    let manifest = registry::Manifest {
        project: "Test".to_string(),
        version: "1".to_string(),
        specifications: vec![
            SpecificationEntry {
                id: "S1".to_string(),
                blueprints: vec![BlueprintEntry {
                    id: "B1".to_string(),
                    ..Default::default()
                }],
                ..Default::default()
            },
            SpecificationEntry {
                id: "S2".to_string(),
                blueprints: vec![BlueprintEntry {
                    id: "B1".to_string(),
                    ..Default::default()
                }],
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let manifest_content = serde_json::to_string_pretty(&manifest).unwrap();
    fs::write(reg_dir.join("manifest.json"), &manifest_content).unwrap();

    // Create tasks in READY status on main
    let t1_ready = Task {
        id: "T1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    setup_task(&path, "S1", "B1", &t1_ready);
    setup_task(&path, "S2", "B1", &t1_ready);

    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["add", "."])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "-m", "init manifest"])
        .output()
        .unwrap();

    // 2. Branch A: marks S1-B1-T1 as APPROVED
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "-b", "task/S1-B1-T1"])
        .output()
        .unwrap();
    let t1_approved = Task {
        id: "T1".to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    setup_task(&path, "S1", "B1", &t1_approved);

    // Modify manifest.json slightly to cause a conflict later
    let mut manifest_a = manifest.clone();
    manifest_a.version = "1.1".to_string();
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest_a).unwrap(),
    )
    .unwrap();

    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["add", "."])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "-m", "approve T1 and bump version"])
        .output()
        .unwrap();

    // 3. Branch B: marks S2-B1-T1 as APPROVED (from main)
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "main"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "-b", "task/S2-B1-T1"])
        .output()
        .unwrap();
    setup_task(&path, "S2", "B1", &t1_approved);

    // Modify manifest.json slightly to cause a conflict
    let mut manifest_b = manifest.clone();
    manifest_b.project = "Test Project".to_string();
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest_b).unwrap(),
    )
    .unwrap();

    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["add", "."])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "-m", "approve T2 and rename project"])
        .output()
        .unwrap();

    // 4. Merge Branch A into main
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "main"])
        .output()
        .unwrap();

    // Mark S1-B1-T1 as Approved on main so run() picks it up
    setup_task(&path, "S1", "B1", &t1_approved);
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["add", "."])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "-m", "prepare S1 for merge"])
        .output()
        .unwrap();

    run(path.clone()).expect("First merge should succeed");

    // 5. Merge Branch B into main -> Should have conflict in manifest.json but succeed autonomously

    // Mark S2-B1-T1 as Approved on main so run() picks it up
    setup_task(&path, "S2", "B1", &t1_approved);
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["add", "."])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "-m", "prepare S2 for merge"])
        .output()
        .unwrap();

    let res = run(path.clone());

    // Verification
    assert!(
        res.is_ok(),
        "Semantic merge should have resolved the conflict: {:?}",
        res.err()
    );

    let merged_manifest_content = fs::read_to_string(reg_dir.join("manifest.json")).unwrap();
    let merged_manifest: registry::Manifest =
        serde_json::from_str(&merged_manifest_content).unwrap();

    assert_eq!(merged_manifest.version, "1.1");
    assert_eq!(merged_manifest.project, "Test Project");

    // Verification of Audit Log (RE-21, T24 requirement)
    let audit_log_path = path.join("forge/archives/S2-B1-T1/audit.log");
    assert!(
        audit_log_path.exists(),
        "Audit log should exist in the archive for the merged task"
    );
    let audit_content = fs::read_to_string(audit_log_path).unwrap();
    assert!(
        audit_content.contains("Autonomous resolution of manifest.json successful"),
        "Audit log should contain the autonomous resolution event"
    );
}

#[tokio::test]
async fn test_non_resolvable_semantic_conflict() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().join("repo");
    fs::create_dir_all(&path).unwrap();

    setup_git_repo(&path);

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    let manifest = registry::Manifest {
        project: "Test".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .unwrap();

    let t1_ready = Task {
        id: "T1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    setup_task(&path, "S1", "B1", &t1_ready);

    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["add", "."])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "-m", "init"])
        .output()
        .unwrap();

    // Branch A: version -> 1.1
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "-b", "task/S1-B1-T1"])
        .output()
        .unwrap();
    let t1_approved = Task {
        id: "T1".to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    setup_task(&path, "S1", "B1", &t1_approved);
    let mut manifest_a = manifest.clone();
    manifest_a.version = "1.1".to_string();
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest_a).unwrap(),
    )
    .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["add", "."])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "-m", "A"])
        .output()
        .unwrap();

    // Branch B: version -> 1.2
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "main"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "-b", "task/S2-B1-T1"])
        .output()
        .unwrap();
    // We need S2 to exist in manifest for run() to see it
    let mut manifest_b = manifest.clone();
    manifest_b.version = "1.2".to_string();
    // Add S2 to manifest
    manifest_b.specifications.push(SpecificationEntry {
        id: "S2".to_string(),
        blueprints: vec![BlueprintEntry {
            id: "B1".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    });
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest_b).unwrap(),
    )
    .unwrap();
    setup_task(&path, "S2", "B1", &t1_approved);
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["add", "."])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "-m", "B"])
        .output()
        .unwrap();

    // Merge A
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "main"])
        .output()
        .unwrap();
    setup_task(&path, "S1", "B1", &t1_approved);
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["add", "."])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "-m", "prep A"])
        .output()
        .unwrap();
    run(path.clone()).unwrap();

    // Merge B -> Conflict in 'version' field
    setup_task(&path, "S2", "B1", &t1_approved);
    // On main, S2 must be in manifest for run() to pick it up
    let mut manifest_main = manifest_a.clone();
    manifest_main.specifications.push(SpecificationEntry {
        id: "S2".to_string(),
        blueprints: vec![BlueprintEntry {
            id: "B1".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    });
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest_main).unwrap(),
    )
    .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["add", "."])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "-m", "prep B"])
        .output()
        .unwrap();

    let res = run(path.clone());
    assert!(res.is_err());
    let err = res.unwrap_err().to_string();
    assert!(err.contains("Merge conflict in S2-B1-T1"));
    assert!(err.contains("version"));
}

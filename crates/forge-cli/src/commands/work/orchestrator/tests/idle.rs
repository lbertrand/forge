use super::*;

#[tokio::test]
async fn test_orchestrator_idle_break() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_manifest(&path, vec![]); // Creates manifest.json and furnace lock
    setup_mock_gemini(&path);

    let mut buffer = Vec::new();
    // Test that max_pulses = 0 correctly exits the loop early.
    let result = run_with_writer(path, &mut buffer, false, Some(0), 1, false, None).await;
    assert!(result.is_ok());
    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Pulse limit reached (0)."));
}

#[tokio::test]
async fn test_orchestrator_manifest_missing() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // We need the furnace lock to even get to the manifest check
    let runtime_dir = path.join("forge/.runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

    let mut buffer = Vec::new();
    let result = run_with_writer(path, &mut buffer, false, None, 1, false, None).await;
    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("Manifest not found")
    );
}

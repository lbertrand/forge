pub mod errors;
pub mod ready;
pub mod review;
pub mod spawner;
pub mod sync;

use forge_core::registry::{
    BlueprintEntry, BlueprintStatus, Manifest, SpecificationEntry, Task, TaskStatus,
};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::path::{Path, PathBuf};

pub fn setup_git_repo(path: &Path) {
    let _ = std::process::Command::new("git")
        .arg("-C")
        .arg(path)
        .arg("init")
        .output();
    let _ = std::process::Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["config", "user.email", "test@example.com"])
        .output();
    let _ = std::process::Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["config", "user.name", "Test User"])
        .output();
    fs::write(path.join("initial.txt"), "init").unwrap();
    let _ = std::process::Command::new("git")
        .arg("-C")
        .arg(path)
        .arg("add")
        .arg(".")
        .output();
    let _ = std::process::Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["commit", "-m", "initial"])
        .output();
}

pub fn setup_mock_gemini(path: &Path, exit_code: i32) -> PathBuf {
    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let gemini_path = bin_dir.join("gemini");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let script = format!(
            r#"#!/bin/sh
echo "activity"
# Mock script that is robust for hierarchical structure
CONTEXT_FILE="forge/.runtime/CONTEXT.md"

if [ -f "$CONTEXT_FILE" ]; then
  GLOBAL_ID=$(grep "global_id:" "$CONTEXT_FILE" | head -n 1 | cut -d':' -f2 | xargs)
else
  # If no context file, try to derive from path (for old tests)
  GLOBAL_ID="S0001-B001-T01"
fi

mkdir -p forge/.runtime/pulses

if [ -f "MOCK_LOGICALLY_IMPOSSIBLE" ]; then
  printf '{{"context":{{"assigned_role":"FOREMAN","current_phase":"COMPLETED","failure_count":0,"completed_steps":[],"planned_steps":[]}},"findings":[{{\"agent\":\"test\",\"verdict\":\"LOGICALLY_IMPOSSIBLE\",\"details\":\"test\",\"timestamp_secs\":0}}],"memory":[],"checkpoints":[]}}' > "forge/.runtime/pulses/$GLOBAL_ID.json"
elif [ -f "MOCK_BATON_FAIL" ]; then
  # No baton pass (role remains current)
  printf "{{\n  \"context\": {{\n    \"assigned_role\": \"$FORGE_AGENT_ROLE\",\n    \"current_phase\": \"IMPLEMENTATION\",\n    \"failure_count\": 0,\n    \"completed_steps\": [],\n    \"planned_steps\": []\n  }},\n  \"findings\": [],\n  \"memory\": [],\n  \"checkpoints\": []\n}}" > "forge/.runtime/pulses/$GLOBAL_ID.json"
else
  # Success pass
  printf '{{"context":{{"assigned_role":"FOREMAN","current_phase":"COMPLETED","failure_count":0,"completed_steps":[],"planned_steps":[]}},"findings":[],"memory":[],"checkpoints":[]}}' > "forge/.runtime/pulses/$GLOBAL_ID.json"
fi

echo "pulse COMPLETED"
exit {}"#,
            exit_code
        );

        fs::write(&gemini_path, script).unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
    }
    gemini_path
}

pub fn setup_furnace_lock(path: &Path) {
    let runtime_dir = path.join("forge/.runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();
}

pub fn setup_agent_assets(path: &Path) {
    let agent_dir = path.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::write(
        agent_dir.join("smith.md"),
        "# SMITH\n@forge/protocol.md\n@forge/.runtime/CONTEXT.md",
    )
    .unwrap();
    fs::write(
        agent_dir.join("chief.md"),
        "# CHIEF\n@forge/protocol.md\n@forge/.runtime/CONTEXT.md",
    )
    .unwrap();
}

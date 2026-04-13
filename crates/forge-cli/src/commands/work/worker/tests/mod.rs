pub mod coverage_ext;
pub mod errors;
pub mod proposed;
pub mod ready;
pub mod review;
pub mod spawner;
pub mod sync;

use forge_core::registry::{Task, TaskStatus};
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

GLOBAL_ID=$(echo "$@" | grep -o 'global_id: [A-Z0-9-]*' | cut -d' ' -f2)
if [ -z "$GLOBAL_ID" ]; then
  # If no global_id in prompt, try to derive from path (for old tests)
  GLOBAL_ID="S0001-B001-T01"
fi

if [ -n "$FORGE_ROOT" ]; then
  RUNTIME_DIR="$FORGE_ROOT/forge/.runtime/tasks/$GLOBAL_ID"
else
  RUNTIME_DIR="forge/.runtime/tasks/$GLOBAL_ID"
fi

mkdir -p "$RUNTIME_DIR"

if [ -f "MOCK_LOGICALLY_IMPOSSIBLE" ]; then
  printf '{{"context":{{"status":"IN_PROGRESS","assigned_role":"FOREMAN","current_phase":"IMPLEMENTATION","failure_count":0,"completed_steps":[],"planned_steps":[]}},"findings":[{{\"agent\":\"test\",\"verdict\":\"LOGICALLY_IMPOSSIBLE\",\"details\":\"test\",\"timestamp_secs\":0}}],"memory":[],"checkpoints":[]}}' > "$RUNTIME_DIR/pulse.json"
elif [ -f "MOCK_BATON_FAIL" ]; then
  # No baton pass (role remains current)
  if [ "$FORGE_AGENT_ROLE" = "CHIEF" ]; then
    STATUS="REVIEW"
  else
    STATUS="IN_PROGRESS"
  fi
  printf "{{\n  \"context\": {{\n    \"status\": \"$STATUS\",\n    \"assigned_role\": \"$FORGE_AGENT_ROLE\",\n    \"current_phase\": \"IMPLEMENTATION\",\n    \"failure_count\": 0,\n    \"completed_steps\": [],\n    \"planned_steps\": []\n  }},\n  \"findings\": [],\n  \"memory\": [],\n  \"checkpoints\": []\n}}" > "$RUNTIME_DIR/pulse.json"
else
  # Success pass - move to REVIEW phase if we were in IMPLEMENTATION
  if [ "$FORGE_AGENT_ROLE" = "SMITH" ]; then
    PHASE="REVIEW"
    STATUS="IN_PROGRESS"
    ROLE="FOREMAN"
  elif [ "$FORGE_AGENT_ROLE" = "FOREMAN" ]; then
    PHASE="REVIEW"
    STATUS="REVIEW"
    ROLE="CHIEF"
  elif [ "$FORGE_AGENT_ROLE" = "CHIEF" ]; then
    PHASE="REVIEW"
    STATUS="PROPOSED"
    ROLE="FOREMAN"
  else
    PHASE="IMPLEMENTATION"
    STATUS="IN_PROGRESS"
    ROLE="FOREMAN"
  fi
  printf "{{\n  \"context\": {{\n    \"status\": \"$STATUS\",\n    \"assigned_role\": \"$ROLE\",\n    \"current_phase\": \"$PHASE\",\n    \"failure_count\": 0,\n    \"completed_steps\": [],\n    \"planned_steps\": []\n  }},\n  \"findings\": [],\n  \"memory\": [],\n  \"checkpoints\": []\n}}" > "$RUNTIME_DIR/pulse.json"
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
    fs::write(agent_dir.join("smith.md"), "# SMITH\n@forge/protocol.md").unwrap();
    fs::write(agent_dir.join("chief.md"), "# CHIEF\n@forge/protocol.md").unwrap();
}

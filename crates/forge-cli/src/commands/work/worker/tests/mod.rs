pub mod agy_executor;
pub mod errors;
pub mod executor;
pub mod executor_args;
pub mod executor_discovery;
pub mod fallback_warning;
pub mod interactive_bdd;
pub mod proposed;
pub mod ready;
pub mod ready_bdd;
pub mod ready_coverage;
pub mod ready_edge_cases;
pub mod ready_final_coverage;
pub mod ready_more_coverage;
pub mod review;
pub mod review_edge_cases;
pub mod spawner;
pub mod sync;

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
  printf '{{"context":{{"status":"IN_PROGRESS","phase":"INSPECTION_PENDING","failure_count":0}}}}' > "$RUNTIME_DIR/pulse.json"
  printf '{{"ts":0,"agent":"test","type":"VERDICT","verdict":"LOGICALLY_IMPOSSIBLE","details":"test"}}\n' >> "$RUNTIME_DIR/findings.log"
elif [ -f "MOCK_BATON_FAIL" ]; then
  # No baton pass (phase remains current)
  if [ "$FORGE_AGENT_ROLE" = "SMITH" ]; then
    PHASE="IMPLEMENTATION"
    STATUS="IN_PROGRESS"
  elif [ "$FORGE_AGENT_ROLE" = "CHIEF" ]; then
    PHASE="REVIEW"
    STATUS="REVIEW"
  elif [ "$FORGE_AGENT_ROLE" = "FOREMAN" ]; then
    PHASE="REVIEW_PENDING"
    STATUS="REVIEW"
  else
    PHASE="IMPLEMENTATION"
    STATUS="IN_PROGRESS"
  fi
  printf "{{\n  \"context\": {{\n    \"status\": \"$STATUS\",\n    \"phase\": \"$PHASE\",\n    \"failure_count\": 0\n  }}\n}}" > "$RUNTIME_DIR/pulse.json"
else
  # Success pass
  if [ "$FORGE_AGENT_ROLE" = "SMITH" ]; then
    PHASE="INSPECTION_PENDING"
    STATUS="IN_PROGRESS"
  elif [ "$FORGE_AGENT_ROLE" = "INSPECTOR" ]; then
    PHASE="AUDIT_PENDING"
    STATUS="IN_PROGRESS"
  elif [ "$FORGE_AGENT_ROLE" = "AUDITOR" ]; then
    PHASE="REVIEW_PENDING"
    STATUS="IN_PROGRESS"
  elif [ "$FORGE_AGENT_ROLE" = "CHIEF" ]; then
    PHASE="REVIEW" 
    STATUS="REVIEW"
  else
    PHASE="IMPLEMENTATION"
    STATUS="IN_PROGRESS"
  fi
  printf "{{\n  \"context\": {{\n    \"status\": \"$STATUS\",\n    \"phase\": \"$PHASE\",\n    \"failure_count\": 0\n  }}\n}}" > "$RUNTIME_DIR/pulse.json"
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
        // During transition, we force the mock to be picked up as agy too
        std::env::set_var("FORGE_AGY_BINARY", &gemini_path);
    }
    gemini_path
}

pub fn setup_mock_agy(path: &Path, exit_code: i32) -> PathBuf {
    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let agy_path = bin_dir.join("agy");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let script = format!(
            r#"#!/bin/sh
# Log arguments to a file for verification in tests
echo "$@" > "{}/agy_args.log"
env > "{}/agy_env.log"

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

# Success pass
if [ "$FORGE_AGENT_ROLE" = "SMITH" ]; then
  PHASE="INSPECTION_PENDING"
  STATUS="IN_PROGRESS"
else
  PHASE="IMPLEMENTATION"
  STATUS="IN_PROGRESS"
fi
printf "{{\n  \"context\": {{\n    \"status\": \"$STATUS\",\n    \"phase\": \"$PHASE\",\n    \"failure_count\": 0\n  }}\n}}" > "$RUNTIME_DIR/pulse.json"

echo "pulse COMPLETED"
exit {}"#,
            path.display(),
            path.display(),
            exit_code
        );

        fs::write(&agy_path, script).unwrap();
        let mut perms = fs::metadata(&agy_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&agy_path, perms).unwrap();
    }
    unsafe {
        std::env::set_var("FORGE_AGY_BINARY", &agy_path);
        // Ensure gemini doesn't interfere
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
    agy_path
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

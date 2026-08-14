pub mod agy_executor;
pub mod errors;
pub mod executor;
pub mod executor_args;
pub mod executor_discovery;
pub mod optimizations_unit;
pub mod proposed;
pub mod provider_aware_formatting;
pub mod spawner;
pub mod sync;
pub mod worker_approved;
pub mod worker_errors_unit;
pub mod worker_ready;
pub mod worker_review;
pub mod worker_review_unit;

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

pub fn setup_mock_cli(path: &Path, bin_name: &str, exit_code: i32) -> PathBuf {
    setup_mock_cli_ext(path, bin_name, exit_code, true)
}

pub fn setup_mock_cli_ext(path: &Path, bin_name: &str, exit_code: i32, force: bool) -> PathBuf {
    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join(bin_name);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let script = format!(
            r#"#!/bin/sh
# Log arguments to a file for verification in tests
echo "$@" > "{path}/{bin_name}_args.log"
env > "{path}/{bin_name}_env.log"

# Validation logic to ensure "appropriate response" to flags
if [ "{bin_name}" = "agy" ]; then
  if [ "$1" = "models" ]; then
    echo "gemini-3.6-flash   Gemini 3.6 Flash"
    echo "gemini-3.1-pro     Gemini 3.1 Pro"
    exit 0
  fi
  if echo "$@" | grep -q -- "/usage"; then
    printf "Gemini Models\tWeekly Limit Remaining\t80%%\t2026-08-18T20:37:06Z\n"
    exit 0
  fi
  if [ -n "$FORGE_MODEL" ] && [ "$ANTIGRAVITY_MODEL" != "$FORGE_MODEL" ]; then
    echo "ERROR: ANTIGRAVITY_MODEL not set correctly" >&2
    exit 1
  fi
  if echo "$@" | grep -q -- "--prompt-interactive"; then
    echo "INTERACTIVE_MODE"
    exit 0
  fi
  if ! echo "$@" | grep -q -- "--log-file"; then
    echo "ERROR: agy requires --log-file" >&2
    exit 1
  fi
  if ! echo "$@" | grep -q -- "--dangerously-skip-permissions" || ! echo "$@" | grep -q -- "--print"; then
    echo "ERROR: agy requires --dangerously-skip-permissions and --print in non-interactive mode" >&2
    exit 1
  fi
fi

if [ "{bin_name}" = "other-cli" ]; then
  if [ -n "$FORGE_MODEL" ] && [ "$OTHER_CLI_MODEL" != "$FORGE_MODEL" ]; then
    echo "ERROR: OTHER_CLI_MODEL not set correctly" >&2
    exit 1
  fi
  if ! echo "$@" | grep -q -- "--skip-trust"; then
    echo "ERROR: other-cli requires --skip-trust" >&2
    exit 1
  fi
  if echo "$@" | grep -q -- "-i"; then
    echo "INTERACTIVE_MODE"
  elif ! echo "$@" | grep -q -- "-p" || ! echo "$@" | grep -q -- "-y"; then
    echo "ERROR: other-cli requires -p and -y in non-interactive mode" >&2
    exit 1
  fi
fi

echo "activity"
# Mock script that is robust for hierarchical structure

GLOBAL_ID=$(echo "$@" | grep -o 'global_id: [A-Z0-9-]*' | cut -d' ' -f2)
if [ -z "$GLOBAL_ID" ]; then
  # If no global_id in prompt, try to derive from path (for old tests)
  GLOBAL_ID="S0001-B001-T01"
fi

# Always use the test-specific path passed during setup to ensure strict isolation
RUNTIME_DIR="{path}/forge/_runtime/tasks/$GLOBAL_ID"


mkdir -p "$RUNTIME_DIR"

if [ -f "MOCK_LOGICALLY_IMPOSSIBLE" ]; then
  # Findings are now in a separate log file
  printf '{{"ts":'$(date +%s)',"agent":"test","type":"VERDICT","verdict":"LOGICALLY_IMPOSSIBLE","details":"test"}}\n' > "$RUNTIME_DIR/findings.log"
  printf '{{"context":{{"phase":"PROPOSED","status":"DEAD-LETTER"}}}}' > "$RUNTIME_DIR/pulse.json"
elif [ -f "MOCK_CLIPPY_FAIL" ]; then
  printf '{{"ts":'$(date +%s)',"agent":"test","type":"VERDICT","verdict":"FAIL","details":"clippy failed"}}\n' > "$RUNTIME_DIR/findings.log"
  printf '{{"context":{{"phase":"REWORK_REQUIRED","status":"IN_PROGRESS","failure_count":1}}}}' > "$RUNTIME_DIR/pulse.json"
  exit 1
elif [ -f "MOCK_TEST_FAIL" ]; then
  printf '{{"ts":'$(date +%s)',"agent":"test","type":"VERDICT","verdict":"FAIL","details":"tests failed"}}\n' > "$RUNTIME_DIR/findings.log"
  printf '{{"context":{{"phase":"REWORK_REQUIRED","status":"IN_PROGRESS","failure_count":1}}}}' > "$RUNTIME_DIR/pulse.json"
  exit 1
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
    PHASE="INSPECTION"
    STATUS="IN_PROGRESS"
  elif [ "$FORGE_AGENT_ROLE" = "INSPECTOR" ]; then
    PHASE="AUDIT"
    STATUS="IN_PROGRESS"
  elif [ "$FORGE_AGENT_ROLE" = "AUDITOR" ]; then
    PHASE="REVIEW"
    STATUS="IN_PROGRESS"
  elif [ "$FORGE_AGENT_ROLE" = "CHIEF" ]; then
    PHASE="PROPOSED" 
    STATUS="PROPOSED"
  elif [ "$FORGE_AGENT_ROLE" = "PLANNER" ]; then
    if [ -f "MOCK_LOGICALLY_IMPOSSIBLE" ] || [ -f "MOCK_CLIPPY_FAIL" ] || [ -f "MOCK_TEST_FAIL" ]; then
       PHASE="IDLE"
       STATUS="STUCK"
    else
       PHASE="IDLE"
       STATUS="READY"
    fi
  elif [ "$FORGE_AGENT_ROLE" = "FOREMAN" ]; then
    PHASE="IMPLEMENTATION"
    STATUS="IN_PROGRESS"
  elif [ "$FORGE_AGENT_ROLE" = "INTEGRATOR" ]; then
    PHASE="IDLE"
    STATUS="COMPLETED"
  else
    # Safety fallback
    PHASE="IDLE"
    STATUS="STUCK"
  fi
  printf "{{\n  \"context\": {{\n    \"status\": \"$STATUS\",\n    \"phase\": \"$PHASE\",\n    \"failure_count\": 0\n  }}\n}}" > "$RUNTIME_DIR/pulse.json"
fi

echo "pulse COMPLETED"
exit {exit_code}"#,
            path = path.display(),
            bin_name = bin_name,
            exit_code = exit_code
        );

        fs::write(&bin_path, script).unwrap();
        let mut perms = fs::metadata(&bin_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&bin_path, perms).unwrap();
    }

    // Set environment variables based on bin_name
    unsafe {
        if bin_name == "agy" {
            std::env::set_var("FORGE_AGY_BINARY", &bin_path);
            if force {
                std::env::set_var("FORGE_FORCE_CLI", "agy");
            }
        } else if bin_name == "other-cli" {
            std::env::set_var("FORGE_OTHER_CLI_BINARY", &bin_path);
            if force {
                std::env::set_var("FORGE_FORCE_CLI", "other-cli");
            }
        }
    }

    bin_path
}

pub fn setup_mock_cli_provider(path: &Path, exit_code: i32) -> PathBuf {
    setup_mock_cli(path, "agy", exit_code)
}

pub fn setup_furnace_lock(path: &Path) {
    let runtime_dir = path.join("forge/_runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();
}

pub fn setup_agent_assets(path: &Path) {
    let agent_dir = path.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::write(agent_dir.join("smith.md"), "# SMITH\nforge/protocol.md").unwrap();
    fs::write(agent_dir.join("chief.md"), "# CHIEF\nforge/protocol.md").unwrap();
    fs::write(agent_dir.join("foreman.md"), "# FOREMAN\nforge/protocol.md").unwrap();
    fs::write(agent_dir.join("analyst.md"), "# ANALYST\nforge/protocol.md").unwrap();
    fs::write(agent_dir.join("auditor.md"), "# AUDITOR\nforge/protocol.md").unwrap();
    fs::write(
        agent_dir.join("inspector.md"),
        "# INSPECTOR\nforge/protocol.md",
    )
    .unwrap();
    fs::write(
        agent_dir.join("integrator.md"),
        "# INTEGRATOR\nforge/protocol.md",
    )
    .unwrap();
    fs::write(agent_dir.join("planner.md"), "# PLANNER\nforge/protocol.md").unwrap();
}

pub fn verify_prompt_formatting(path: &Path, global_id: &str, _use_gemini: bool, persona: &str) {
    // Assert that the command was run with `--agent <persona>`
    let args_log = path.join("agy_args.log");
    if args_log.exists() {
        let args_content = fs::read_to_string(args_log).unwrap();
        assert!(
            args_content.contains(&format!("--agent {}", persona)),
            "agy arguments should contain --agent {}",
            persona
        );
    }

    let tasks_dir = path.join("forge/_runtime/tasks").join(global_id);
    assert!(tasks_dir.exists(), "tasks runtime dir does not exist");
    let entries = fs::read_dir(tasks_dir).unwrap();
    let mut found_log = false;
    for entry in entries {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        if name.starts_with(&format!("agent_{}_", persona)) && name.ends_with(".log") {
            found_log = true;
            let content = fs::read_to_string(entry.path()).unwrap();
            assert!(
                !content.contains("@forge/"),
                "agy log should not contain any @forge/ file references"
            );
            assert!(
                content.contains("# FORGE OPERATIONAL CONTEXT"),
                "agy log should contain operational context"
            );
        }
    }
    assert!(found_log, "did not find log file for persona {}", persona);
}
pub mod logging_and_failures;

pub fn clean_env() {
    unsafe {
        std::env::remove_var("FORGE_ROOT");
        std::env::remove_var("FORGE_MODEL");
    }
}

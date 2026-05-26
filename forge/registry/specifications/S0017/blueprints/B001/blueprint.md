# S0017-B001: Dual-CLI (Gemini/Antigravity) Transition

## 1. Technical Design

### 1.1 Discovery & Priority Logic
The facility will support both `agy` and `gemini` during a transition period.
- **Priority 1**: `FORGE_AGY_BINARY` if set.
- **Priority 2**: `agy` if found in PATH.
- **Priority 3**: `FORGE_GEMINI_BINARY` if set.
- **Priority 4**: `gemini` as final fallback.

### 1.2 Unified Execution Interface
The `RealExecutor` will detect which binary is being used and adjust flags accordingly. It MUST also account for the `is_interactive` field introduced in S0016.

#### 1.2.1 Antigravity (`agy` variant)
- **Environment**: Map `FORGE_MODEL` -> `ANTIGRAVITY_MODEL`.
- **Non-Interactive** (`is_interactive: false`):
  - Flags: `--dangerously-skip-permissions`, `--print`.
- **Interactive** (`is_interactive: true`):
  - Flags: `--prompt-interactive` (or `-i`).
  - *Note*: Permissions should still be auto-approved if possible, or left to user discretion in interactive mode.

#### 1.2.1 Gemini (`gemini` variant)
- **Non-Interactive** (`is_interactive: false`):
  - Flags: `-m <model>`, `--skip-trust`, `-p`, `-y`.
- **Interactive** (`is_interactive: true`):
  - Flags: `-m <model>`, `--skip-trust`, `-i` (or omit `-p` and `-y`).

### 1.3 Provider-Aware Prompt Construction
To handle the discrepancy where `agy` does not support `@<file>` expansion, the `CLIProvider` enum will expose a `format_file_ref(&self, path: &str) -> String` method.
- `CLIProvider::Gemini`: Returns `@<path>`.
- `CLIProvider::Antigravity`: Returns `<path>`.

`SpawnConfig::build_prompt` will accept a reference to `CLIProvider` and use this method for all context injection points (agent persona, manifest, vision, specifications, etc.).

### 1.4 Template Audit
The facility will be updated to remove `@<file>` references from templates (like `GEMINI.md` and test personas). All critical global context (like `forge/protocol.md`) will be explicitly injected by `executor.rs` to ensure CLI-agnostic behavior.

### 1.5 Test Isolation & Facility Safety
To prevent rogue tests from corrupting the production facility state (e.g., creating `pulse.json` in the real `forge/.runtime`), the system will enforce strict isolation.
- `RealExecutor` will check for a `FORGE_TESTING` sentinel.
- If testing, it will mandate that `FORGE_ROOT` is isolated from the real project root.

### 1.6 Small Slices (Protocol Compliance)
Implementation is decomposed into sub-150-line tasks to satisfy RE-26 and RE-30.

## 2. Implementation Plan (Tasks)

- **T01**: Implement `CLIProvider` enum and discovery logic in `executor.rs`.
- **T02**: Implement `agy` flag and environment mapping in `RealExecutor` (including `is_interactive` branch).
- **T03**: Update `spawner.rs` logging to be binary-agnostic and handle interactive mode display.
- **T04**: Update `README.md` and `GEMINI.md` for dual-support documentation.
- **T05**: Update `forge-cli` test helpers (`setup_mock_agy`) to support dual-CLI and interactive state.
- **T06**: Refactor `ready.rs` and `review.rs` tests for dual-CLI validation.
- **T07**: Implement `FORGE_FORCE_CLI` override for manual testing.
- **T08**: Final verification and protocol audit.
- **T09**: Implement provider-aware prompt formatting and audit templates.
- **T10**: Harden test isolation and prevent runtime leakage to production facility.

# S0017: Antigravity CLI Migration

## 1. STATEMENT OF INTENT
- INTENT: Migrate the Forge execution engine from the retired Gemini CLI to the Antigravity CLI (`agy`).
- SCOPE: The `RealExecutor` agent spawning interface and CLI detection/verification logic.
- GOAL: Clean execution of agent pulses using the `agy` CLI with fallback compatibility.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 CLI Discovery & Execution
- Ubiquitous: The facility SHALL prioritize `agy` as the agent execution engine, falling back to `gemini` if `agy` is not discovered in the environment.
- Ubiquitous: The system SHALL support overriding the CLI binary path via `FORGE_AGY_BINARY` (primary) or `FORGE_GEMINI_BINARY` (fallback).
- Ubiquitous: The system SHALL verify the presence of at least one valid agent CLI during environment verification (`forge init`).

### 2.2 Model & Parameter Mapping
- Ubiquitous: The executor SHALL map `FORGE_MODEL` to both `ANTIGRAVITY_MODEL` and `GEMINI_MODEL` during agent startup to ensure compatibility across CLI versions.
- Ubiquitous: The executor SHALL use the `--dangerously-skip-permissions` flag (for `agy`) or `--skip-trust` (for `gemini`) to ensure non-interactive operation during task execution.
- Ubiquitous: The executor SHALL use the `--print` flag to pass the generated prompt to the agent.
- Ubiquitous: The executor SHALL use direct file references (without `@`) when using the Antigravity CLI, and SHALL use `@<file>` syntax when using the Gemini CLI.

### 2.3 Test Isolation
- Ubiquitous: The executor SHALL enforce strict test isolation to prevent runtime leakage to the production facility.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Dynamic Discovery: GIVEN `agy` is installed and `gemini` is installed, WHEN `RealExecutor` starts an agent, THEN the system MUST prioritize `agy`.
- Graceful Fallback: GIVEN `agy` is missing from the environment, WHEN `RealExecutor` starts an agent, THEN the system MUST fallback to `gemini` and emit a deprecation warning to the facility log.
- Dual-Mode Prompt Expansion: GIVEN `RealExecutor` is using `agy`, WHEN constructing the prompt, THEN file references MUST NOT use the `@` prefix.
- Legacy Prompt Expansion: GIVEN `RealExecutor` is using `gemini`, WHEN constructing the prompt, THEN file references MUST use the `@` prefix for CLI-level expansion.
- Test Isolation: GIVEN the system is running in a test environment, WHEN `RealExecutor` attempts to spawn an agent, THEN it MUST verify that `FORGE_ROOT` is isolated from the production workspace to prevent state corruption.

### 3.2 Provable Properties (Invariants)
- P-1 (CLI Priority): The execution engine MUST NOT run a `gemini` agent command if a valid `agy` binary is available.
- P-2 (Isolation Integrity): No agent command spawned in a test environment shall access or modify the production `FORGE_ROOT`.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Deprecating Gemini CLI support entirely in this migration phase (fallback support must be preserved).

### 4.2 Technical Constraints (RE-35)
- `agy` CLI binary: Required host runtime dependency.
- `gemini` CLI binary: Retained fallback runtime dependency.

### 4.3 Architectural Rationale
- Selected Approach: A dynamic discovery and fallback wrapper in `RealExecutor` using environment variables.
- Alternatives Considered: 
  - **Maintain Gemini CLI:** Rejected because the tool is deprecated and lacks latest features.
  - **Direct implementation of Agent Harness:** Rejected as out-of-scope.
- Expected Consequences: 
  - Future agent updates will use the `ANTIGRAVITY_*` namespace.
  - Remove legacy `gemini` flags (like `-m`).

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- Successful execution of all tests and verification pulses using `agy` as the primary execution engine.

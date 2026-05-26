# B001: Dual-CLI (Gemini/Antigravity) Transition

## 1. OBJECTIVE
- INTENT: Support both `agy` and `gemini` executors during a transition period, ensuring seamless command execution and formatting.
- GOAL: Clean execution of agent pulses using either CLI, selected automatically by environmental discovery.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
Isolate the dynamic execution selection and flag mapping inside the `RealExecutor` in `crates/forge-cli/src/commands/work/worker/executor.rs`.

### 2.2 Interface Contracts (RE-29)
- `CLIProvider`: Enum with `Gemini` and `Antigravity` variants. Exposes `format_file_ref(&self, path: &str) -> String` to handle prefix formatting.

### 2.3 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- Agent Spawning Boundary: Trait: `AgentExecutor` | Real impl: `RealExecutor` | Test double: `MockExecutor`

### 2.4 Hyrum's Law Awareness
- Environmental variables like `FORGE_FORCE_CLI` can override the discovery priority.

### 2.5 External Dependencies (RE-35)
- `agy` CLI binary: Host agent execution CLI.
- `gemini` CLI binary: Retained legacy fallback CLI.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- CLI Discovery: GIVEN both `agy` and `gemini` in PATH WHEN executing an agent THEN prioritize `agy`.
- Fallback Execution: GIVEN `agy` is missing from the host system WHEN executing an agent THEN fall back to `gemini`.

### 3.2 Provable Properties (Invariants)
- P-1 (CLI-Priority): The execution engine MUST NOT run a `gemini` agent command if a valid `agy` binary is available.

## 4. SUCCESS CRITERIA
- 100% of CLI-driven agent pulses pass validation with both `agy` and `gemini` executors.

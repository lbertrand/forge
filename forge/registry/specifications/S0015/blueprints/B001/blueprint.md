# B001: HUMBLE OBJECT — SURGICAL EXTRACTION

## 1. OBJECTIVE
Extract the untestable process-spawning boundary into a single `AgentExecutor` trait, making the orchestration layer fully unit-testable via sequential, component-level mock injection.

## 2. TECHNICAL DESIGN

### 2.1 The I/O Shim: `executor.rs`
The "Humble Object" is a new file `crates/forge-cli/src/commands/work/worker/executor.rs` containing:
- `trait AgentExecutor`: The mockable interface for process spawning.
- `struct RealExecutor`: The production implementation using `tokio::process::Command`.
- `struct MockExecutor`: The test double for simulating agent behaviors (Success, Timeout, Exit Code).
- `struct AgentProcess`: SHALL implement `Debug` to facilitate test assertions (e.g., `unwrap_err()`).

### 2.2 Surgical Extraction Strategy
Refactoring occurs file-by-file to maintain 100% operational stability:
1. **Spawner Layer:** Refactor `spawner.rs` to delegate I/O. Add unit tests for log processing and timeouts.
2. **State Logic:** Refactor `ready.rs` and `review.rs` individually. Add unit tests for state machine transitions using `MockExecutor`.
3. **The Loop:** Refactor `orchestrator.rs` to hold the executor. Verify the entire facility flow (promotion, escalation) without side effects.

### 2.3 Interface Contracts (RE-29)
- `AgentExecutor::start(config: SpawnConfig) -> Result<AgentProcess>`

### 2.4 Provable Properties (Invariants)
- P-1 (Boundary Isolation): All `tokio::process::Command` calls SHALL reside exclusively in `executor.rs`.
- P-2 (Mock Purity): `MockExecutor` SHALL never spawn real processes.
- P-3 (Coverage): Each refactored orchestration file SHALL achieve ≥95% line coverage.

### 2.5 Pragmatic Exclusion
`executor.rs` (the real impl) is the only "Pragmatic Exclusion" from coverage enforcement, as its untestability is structural.
Async artifacts in `spawner.rs` (e.g., `pending().await` in dead branches of `select!`) MAY be excluded using `#[cfg(not(tarpaulin_include))]` if they prevent hitting the 95% threshold.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- **Mock Failure Injection:** GIVEN a `MockExecutor` returning a 127 exit code, WHEN `process_ready_task` is called, THEN the orchestration error handling is verified.
- **Timeout Simulation:** GIVEN a `MockExecutor` that hangs, WHEN the spawner timeout fires, THEN the clean exit path is verified.
- **Governor Loop Verification:** GIVEN a mock registry, WHEN the orchestrator runs with `MockExecutor`, THEN multiple task promotions are verified in a single unit test.

## 4. SUCCESS CRITERIA
- RE-05 Compliance: Effectful shell aggregate coverage ≥97%.
- Granularity: Refactoring is completed in testable slices (T03-T08).
- Zero Regressions: Existing integration tests continue to pass with `RealExecutor`.

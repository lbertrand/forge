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
Refactoring occurs file-by-file with high granularity to ensure stability (RE-30):
1. **Spawner Layer (T04):** Refactor `spawner.rs` to delegate I/O.
2. **Ready Core (T05):** Refactor `ready.rs` for primary transitions (READY -> REVIEW/STUCK).
3. **Ready Edge Cases (T09):** Refactor `ready.rs` for escalation (DEAD-LETTER) and impossible states.
4. **Review Core (T06):** Refactor `review.rs` for primary transitions (REVIEW -> APPROVED/STUCK).
5. **Review Edge Cases (T10):** Refactor `review.rs` for escalation and impossible states.
6. **Orchestrator Modularization (T11-T15):** Decompose the monolithic `orchestrator.rs` (580 lines) into testable components to satisfy RE-28 and enable 95% unit coverage.
   - **T11:** Extract `promoter.rs` (Promotion & Deadlock Detection).
   - **T12:** Extract `dispatcher.rs` (Task Execution Loop).
   - T13: Unit test promoter.rs via MockExecutor.
   - T14: Unit test dispatcher.rs via MockExecutor.
   - T15: Unit test: orchestrator.rs (Coordination & Shutdown).
   - T17: Unit test: orchestrator.rs (Escalation & Robustness).
   7. Hardening (T16): Final aggregate coverage and documentation.

   ### 2.3 Interface Contracts (RE-29)
   - `AgentExecutor::start(config: SpawnConfig) -> Result<AgentProcess>`

   ### 2.4 Provable Properties (Invariants)
   - P-1 (Boundary Isolation): All `tokio::process::Command` calls SHALL reside exclusively in `executor.rs`.
   - P-2 (Mock Purity): `MockExecutor` SHALL never spawn real processes.
   - P-3 (Coverage): Each refactored orchestration file SHALL achieve ≥90% line coverage (Shell baseline per RE-05).
   - P-4 (Integrity): The Orchestrator SHALL NOT start if the Registry is inconsistent (Pre-flight Sync).

   ### 2.5 Pragmatic Exclusion
   `executor.rs` (the real impl) is the only "Pragmatic Exclusion" from coverage enforcement.

   ### 2.6 Coverage Hardening Techniques
   To satisfy RE-05 (95% coverage) in orchestration modules containing I/O and async loops:
   - FailingWriter: Implement a `FailingWriter` trait double that returns `Err` to exercise `writeln!(...)??` branches.
   - Async Delay: Use `tokio::time::pause()` or configured `MockExecutor` delays to trigger race conditions in `tokio::select!` shutdown paths.
   - File System Mocks: Use `tempfile` and surgical `std::fs::remove_file` calls between pre-flight and dispatch to exercise "In-flight Robustness" paths.
   - Redundancy Removal: Remove any `read_task` or `read_manifest` calls that are logically covered by the `SyncTool` pre-flight to reduce unreachable branch surface area.

   ## 3. BDD SCENARIOS (RE-20)


### 3.1 Edge Case Catalog
- **Mock Failure Injection:** GIVEN a `MockExecutor` returning a 127 exit code, WHEN `process_ready_task` is called, THEN the orchestration error handling is verified.
- **Timeout Simulation:** GIVEN a `MockExecutor` that hangs, WHEN the spawner timeout fires, THEN the clean exit path is verified.
- **Governor Loop Verification:** GIVEN a mock registry, WHEN the orchestrator runs with `MockExecutor`, THEN multiple task promotions are verified in a single unit test.
- **In-flight Inconsistency:** GIVEN a consistent registry at start, WHEN a task file disappears during the loop, THEN the orchestrator skips the task gracefully.

## 5. ARCHITECTURE DECISION RECORDS (ADR) (RE-24)

### 5.1 ADR-001: Humble Object for Agent Process Spawning
- **Context:** Agent orchestration logic (spawner, ready, review) was structurally untestable because it directly invoked `tokio::process::Command`. This resulted in 78-88% line coverage and required real agent processes for verification.
- **Decision:** Apply the "Humble Object" pattern. Extract the I/O boundary into an `AgentExecutor` trait.
- **Rationale:** Decouples orchestration state transitions from OS-level process management. Enables deterministic unit testing via `MockExecutor`.
- **Alternatives Considered:**
  - **Global Mocks:** Overriding `std::process` via linkage. Discarded: Fragile, requires `unsafe`, platform-dependent.
  - **Integration Only:** Relying on `cli_integration_tests.rs`. Discarded: Fails RE-05 (95% coverage), slow feedback loop, non-deterministic.
- **Consequences:**
  - Orchestration files achieved ≥95% unit coverage.
  - `executor.rs` (Real implementation) is a **Pragmatic Exclusion** from coverage mandates as it contains zero testable logic.

### 5.2 ADR-002: Modular Orchestration Decomposition
- **Context:** The original `orchestrator.rs` was a 580-line monolithic loop managing task promotion, execution dispatch, and shutdown coordination.
- **Decision:** Decompose the monolith into discrete, single-responsibility modules: `promoter.rs` (Promotion & Deadlock), `dispatcher.rs` (Execution Loop), and `escalation.rs` (Failure Handling).
- **Rationale:** Satisfies RE-28 (Scalpel: <500 lines) and improves cognitive load for both humans and agents.
- **Consequences:**
  - Promotion logic can be tested for deadlock detection without spawning processes.
  - Dispatch loop can be tested for shutdown signals and error recovery in isolation.

## 6. SUCCESS CRITERIA
- RE-05 Compliance: Effectful shell aggregate coverage ≥97%.
- Granularity: Refactoring is completed in thin slices (T03-T10, T11-T16).
- Zero Regressions: Existing integration tests continue to pass with `RealExecutor`.
- Safety: Launch-time Registry Sync is enforced.
- Scalpel: No single orchestration file (excluding tests) SHALL exceed 500 lines (RE-28).

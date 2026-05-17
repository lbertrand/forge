# S0015: HUMBLE OBJECT — TESTABLE ORCHESTRATION LAYER

## 1. STATEMENT OF INTENT
- INTENT: Extract the untestable process-spawning boundary into a single `AgentExecutor` trait, making the orchestration layer fully unit-testable via mock injection.
- PREREQUISITE: S0012 (tool-enforced flow) MUST be completed first — S0015 refactors the same orchestration files and would conflict.
- PROBLEM: `orchestrator.rs`, `spawner.rs`, `ready.rs`, and `review.rs` collectively have ~200 missed lines (78–88% coverage) because they call `tokio::process::Command` directly. This makes them structurally untestable without spawning real agent processes.
- PATTERN: Humble Object — isolate the real I/O boundary (`tokio::process::Command` spawning) into one thin file (`executor.rs`). All other orchestration logic depends on the `AgentExecutor` trait and can be tested with a `MockExecutor`.
- GOAL: Perform a Surgical Extraction of the I/O boundary, refactoring each orchestration component individually to ensure zero regressions and high-signal verification.
- GOAL: Bring the effectful shell to ≥95% aggregate coverage. The one file that cannot be tested (`executor.rs` — the real impl) becomes an explicit, documented "Pragmatic Exclusion."

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 AgentExecutor Trait
- Ubiquitous: The system SHALL define an `AgentExecutor` trait in `forge-cli/src/commands/work/worker/executor.rs` with a single method: `async fn spawn(config: SpawnConfig, shutdown_rx: Receiver<bool>) -> Result<()>`.
- Ubiquitous: The `RealExecutor` struct SHALL implement `AgentExecutor` using `tokio::process::Command` — this is the only file that touches real process spawning.
- Ubiquitous: The `MockExecutor` struct SHALL implement `AgentExecutor` for tests, recording calls and returning configurable results without spawning any process.

### 2.2 Surgical Injection
- Ubiquitous: `spawner.rs`, `ready.rs`, `review.rs`, and `orchestrator.rs` SHALL be refactored sequentially (Surgical Extraction) to accept `AgentExecutor`.
- Ubiquitous: Production code SHALL inject `RealExecutor`. Test code SHALL inject `MockExecutor`.
- Ubiquitous: The `MockExecutor` SHALL be defined in a `#[cfg(test)]` module and SHALL NOT be compiled into production binaries.

### 2.3 Coverage Outcome
- Ubiquitous: After this refactoring, the orchestration layer files SHALL each achieve ≥90% line coverage (to account for macro/await noise), with an aggregate target of ≥95% via unit tests using `MockExecutor`.
- Ubiquitous: `executor.rs` (the real impl) SHALL be documented as a "Pragmatic Exclusion" — its untestability is structural, not a gap.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Mock Injection: GIVEN a `MockExecutor` configured to return `Ok(())`, WHEN `process_ready_task` is called, THEN the orchestration logic executes fully without spawning any process.
- Mock Failure: GIVEN a `MockExecutor` configured to return `Err("timeout")`, WHEN `process_ready_task` is called, THEN the error handling path in `ready.rs` is exercised.
- Shutdown Signal: GIVEN a `MockExecutor` and a shutdown channel, WHEN the shutdown signal fires mid-pulse, THEN the orchestrator exits cleanly.

### 3.2 Provable Properties (Invariants)
- Ubiquitous: P-1 (Boundary Isolation): All `tokio::process::Command` calls SHALL reside exclusively in `executor.rs`.
- Ubiquitous: P-2 (Mock Purity): `MockExecutor` SHALL never spawn real processes.
- Ubiquitous: P-3 (Coverage): The orchestration layer (excluding `executor.rs`) SHALL achieve ≥90% line coverage per file and ≥95% aggregate.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope
- Non-Goal: Changing the orchestration logic itself — this is a pure structural refactoring.
- Non-Goal: Mocking the Furnace MCP server — only process spawning is extracted.

### 4.2 Alternative Exploration
- Path A: Full process mocking via `std::process::Command` override — Discarded: requires unsafe global state, fragile.
- Path B: Humble Object trait injection (Selected) — Rationale: clean, idiomatic Rust, zero unsafe code, test doubles are first-class.

## 5. SUCCESS CRITERIA
- Coverage: Effectful shell aggregate ≥95% after refactoring.
- Zero Regressions: All existing tests continue to pass.
- Pragmatic Exclusion: `executor.rs` documented and excluded from coverage enforcement.
# Architecture Decision Records (ADR) - S0015-B001

## ADR-001: Humble Object for Agent Process Spawning
- **Context:** Agent orchestration logic (spawner, ready, review) was structurally untestable because it directly invoked `tokio::process::Command`. This resulted in 78-88% line coverage and required real agent processes for verification.
- **Decision:** Apply the "Humble Object" pattern. Extract the I/O boundary into an `AgentExecutor` trait.
- **Rationale:** Decouples orchestration state transitions from OS-level process management. Enables deterministic unit testing via `MockExecutor`.
- **Alternatives Considered:**
  - **Global Mocks:** Overriding `std::process` via linkage. Discarded: Fragile, requires `unsafe`, platform-dependent.
  - **Integration Only:** Relying on `cli_integration_tests.rs`. Discarded: Fails RE-05 (95% coverage), slow feedback loop, non-deterministic.
- **Consequences:**
  - Orchestration files achieved ≥95% unit coverage.
  - `executor.rs` (Real implementation) is a **Pragmatic Exclusion** from coverage mandates as it contains zero testable logic.

## ADR-002: Modular Orchestration Decomposition
- **Context:** The original `orchestrator.rs` was a 580-line monolithic loop managing task promotion, execution dispatch, and shutdown coordination.
- **Decision:** Decompose the monolith into discrete, single-responsibility modules: `promoter.rs` (Promotion & Deadlock), `dispatcher.rs` (Execution Loop), and `escalation.rs` (Failure Handling).
- **Rationale:** Satisfies RE-28 (Scalpel: <500 lines) and improves cognitive load for both humans and agents.
- **Consequences:**
  - Promotion logic can be tested for deadlock detection without spawning processes.
  - Dispatch loop can be tested for shutdown signals and error recovery in isolation.

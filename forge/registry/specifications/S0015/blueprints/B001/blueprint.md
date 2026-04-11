# B001: HUMBLE OBJECT REFACTORING

## 1. OBJECTIVE
Extract `tokio::process::Command` spawning into a single `AgentExecutor` trait/impl pair, making the orchestration layer fully unit-testable via mock injection.

## 2. TECHNICAL DESIGN (RE-28)

### 2.1 New File: `executor.rs` — I/O Boundary (RE-51, RE-52)
```rust
// forge-cli/src/commands/work/worker/executor.rs
#[async_trait]
pub trait AgentExecutor: Send + Sync {
    async fn spawn(&self, config: SpawnConfig<'_>,
                   shutdown_rx: tokio::sync::watch::Receiver<bool>) -> Result<()>;
}

pub struct RealExecutor;  // calls tokio::process::Command — the ONLY place

#[cfg(test)]
pub struct MockExecutor { pub result: Result<()> }
```

### 2.2 Injection Points
- `spawner.rs` → `spawn_agent()` becomes `executor.spawn()`
- `ready.rs` → `try_process_ready_task()` takes `&dyn AgentExecutor`
- `review.rs` → `process_review_task()` takes `&dyn AgentExecutor`
- `orchestrator.rs` → `run_with_writer()` takes `E: AgentExecutor`

### 2.3 Pragmatic Exclusion
`executor.rs` (the `RealExecutor` impl) is the documented Pragmatic Exclusion — it contains only `tokio::process::Command` calls that require a live OS environment. All other files achieve ≥95% via `MockExecutor`.

### 2.4 Hyrum's Law Awareness
- `MockExecutor` call recording format is observable in tests — keep stable.

### 2.5 External Dependencies (RE-32)
- No new dependencies. Uses existing `tokio`, `anyhow`.

## 3. BDD SCENARIOS (RE-18)

### 3.1 Edge Case Catalog
- GIVEN `MockExecutor::ok()` WHEN `process_ready_task` runs THEN full orchestration logic executes, baton-passing and status sync are verified.
- GIVEN `MockExecutor::err("silence timeout")` WHEN `process_ready_task` runs THEN `handle_task_error` path is exercised.
- GIVEN shutdown signal fires WHEN orchestrator loop is running THEN clean exit is verified without spawning any process.

### 3.2 Provable Properties (Invariants)
- P-1 (Boundary Isolation): All `tokio::process::Command` calls SHALL reside exclusively in `executor.rs`.
- P-2 (Mock Purity): `MockExecutor` SHALL never spawn real processes.
- P-3 (Coverage): Orchestration layer (excluding `executor.rs`) SHALL achieve ≥95% line coverage.

## 4. SUCCESS CRITERIA
- `orchestrator.rs`, `spawner.rs`, `ready.rs`, `review.rs`: ≥95% coverage each.
- `executor.rs`: documented Pragmatic Exclusion, excluded from threshold.
- Zero regressions.

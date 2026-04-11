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

## 3. BDD SCENARIOS (RE-18)
- GIVEN `MockExecutor::ok()` WHEN `process_ready_task` runs THEN full orchestration logic executes, baton-passing and status sync are verified.
- GIVEN `MockExecutor::err("silence timeout")` WHEN `process_ready_task` runs THEN `handle_task_error` path is exercised.
- GIVEN shutdown signal fires WHEN orchestrator loop is running THEN clean exit is verified without spawning any process.

## 4. SUCCESS CRITERIA
- `orchestrator.rs`, `spawner.rs`, `ready.rs`, `review.rs`: ≥95% coverage each.
- `executor.rs`: documented Pragmatic Exclusion, excluded from threshold.
- Zero regressions.

# B0001: INFRASTRUCTURE FOUNDATION

## 1. OBJECTIVE
- INTENT: Implement Primordial Infrastructure of Forge defined in S0001.
- SCOPE: Provide CLI entry point, background MCP server (The Furnace), and atomic registry operations.
- GOAL: Establish Rust-based multi-crate workspace and initial command suite.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
- DELIVERY: Modular CLI in `crates/forge-cli/src/` and background MCP server in `crates/the-furnace/src/`.
- LAUNCHER: Background process management in `crates/forge-core/src/launcher.rs`.
- THE FURNACE: JSON-RPC and SSE implementation in `crates/the-furnace/src/rpc.rs` and `server.rs`.
- AUDIT: Persistent call tracking in `crates/forge-core/src/audit.rs`.
- REGISTRY CORE: Decomposed state management in `crates/forge-core/src/registry/`.
- ATOMICITY: Safe concurrency wrapper in `crates/forge-core/src/transaction.rs`.
- ISOLATION: Managed Git worktrees in `crates/forge-core/src/workspace/`.

#### Data Structures
```rust
struct AtomicTransaction<T> {
    lock_file: File,
    memory_lock: RwLock<T>,
}
```

### 2.2 Provable Properties (Invariants)
- P-1 (Registry Atomicity): Registry update operation shall either succeed entirely or fail without modification.
- P-2 (Worktree Hermeticity): No file modification occurs outside assigned workspace path during pulse.

### 2.3 External Dependencies
- tokio: Async runtime.
- axum: SSE/HTTP transport.
- clap: CLI argument parsing.
- serde: Registry JSON serialization.
- fs2: Process-level file locking.

## 3. BDD SCENARIOS (RE-31)
- Lock Contention: GIVEN second agent requests Registry lock, WHEN first agent holds it, THEN second agent SHALL wait or timeout.
- Process Termination: GIVEN parent CLI process terminates, WHEN Furnace is running, THEN Furnace SHALL exit gracefully.
- Access Restriction: GIVEN Smith agent in task workspace, WHEN registry access is requested, THEN system SHALL return permission error.
- Port Occupation: GIVEN port 3000 is occupied, WHEN forge furnace starts, THEN system SHALL find alternative port or fail.

## 4. SUCCESS CRITERIA
- Environment Readiness: forge init creates functional Forge environment.
- Atomic Integrity: Registry updates proven atomic via stress tests.
- Core Coverage: 100% line coverage for infrastructure core.


# B0001: INFRASTRUCTURE FOUNDATION
Status: VERIFIED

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

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0001-T01 | Initialize Rust Multi-Crate Workspace | COMPLETED |
| B0001-T02 | Implement forge init command | COMPLETED |
| B0001-T03 | Implement Smart Launcher logic | COMPLETED |
| B0001-T04a | Registry Reading & Schema Validation | COMPLETED |
| B0001-T04b | Registry Writing | COMPLETED |
| B0001-T04c | Atomic Transaction Wrapper | COMPLETED |
| B0001-T05 | Implement workspace_ops and Audit Trail | COMPLETED |
| B0001-T06 | Implement forge status command | COMPLETED |
| B0001-T07 | Refactor CLI for Subcommand Modularity | COMPLETED |
| B0001-T08 | Specification-Registry Sync Tool | COMPLETED |
| B0001-T09 | Implement Test Sandbox Helper | COMPLETED |
| B0001-T10 | Implement Workspace Sanitization | COMPLETED |
| B0001-T11 | Dynamic Task Discovery | COMPLETED |
| B0001-T12 | Furnace Persistence & Cleanup | COMPLETED |
| B0001-T13 | Implement MCP Server Core (JSON-RPC/SSE) | COMPLETED |
| B0001-T14 | Implement Registry MCP Tools | COMPLETED |
| B0001-T15 | Implement Workspace MCP Tools | COMPLETED |
| B0001-T16 | Implement Subagent Spawn MCP Tool | COMPLETED |
| B0001-T17 | Implement MCP Audit Trail | COMPLETED |
| B0001-T18 | Implement Protocol Validator | COMPLETED |
| B0001-T19 | Implement EARS Syntax Validation | COMPLETED |
| B0001-T20 | Implement Spec Embedding | COMPLETED |
| B0001-T21 | Implement Orchestration Subcommands | COMPLETED |
| B0001-T22 | Implement Traceability Logic | COMPLETED |
| B0001-T23 | Implement Registry Stress Testing & Heartbeat Verification | COMPLETED |
| B0001-T24 | Refactor SyncTool for Computed Registry State | COMPLETED |
| B0001-T25 | Restore 100% Code Coverage | COMPLETED |
| B0001-T26 | Implement Facility Asset Embedding | COMPLETED |
| B0001-T27 | Implement Facility Update/Migration Logic | COMPLETED |
| B0001-T28 | Standardize Task Statuses across Registry and Code | COMPLETED |
| B0001-T29 | Harden Test Sandbox for Worktree Environments | COMPLETED |
| B0001-T30 | Refine EARS Validation & Standardize Specifications | COMPLETED |
| B0001-T31 | Implement Technology Stack Manifest and Environment Verification | COMPLETED |

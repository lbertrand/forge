# B0001: INFRASTRUCTURE FOUNDATION
Status: VERIFIED

## 1. OBJECTIVE
The objective of this blueprint is to implement the "Primordial Infrastructure" of Forge as defined in Specification S0001. It provides the CLI entry point, the background MCP server (The Furnace), and the atomic registry operations required for all other agents to function. It establishes the Rust-based multi-crate workspace and the initial command suite.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
The system is delivered as a single binary containing both the CLI logic and the MCP server (The Furnace), using a hidden subcommand `forge furnace` for the Smart Launcher.
- **CLI Orchestration:** Uses `tokio::process` to manage The Furnace as a detached background process.
- **The Furnace:** Implements the `Model Context Protocol` using **SSE (Server-Sent Events) over HTTP** as the transport layer to allow multiple concurrent agent sessions. It records every MCP tool call to `forge/audit.log` including parameters, results, and duration.
- **Registry Core:** All Registry manipulation logic (parsing, EARS validation, and file locking) lives exclusively in the `forge-core` crate.
- **Atomicity:** Implements an `AtomicTransaction` wrapper within the `forge-core` crate that combines `flock` (process-level) and `RwLock` (thread-level) to ensure registry integrity.
- **Isolation:** Executes `git worktree add` and `git worktree remove` commands to manage task isolation.

#### Data Structures
```rust
struct AtomicTransaction<T> {
    lock_file: File,
    memory_lock: RwLock<T>,
}
```

### 2.2 Provable Properties (Invariants)
- **P-1 (Registry Atomicity)**: The system shall ensure any Registry update operation either succeeds entirely or fails without modifying any file.
- **P-2 (Worktree Hermeticity)**: The system shall ensure no file modification occurs outside the assigned workspace path during a task pulse.

### 2.3 External Dependencies
- `tokio`: Asynchronous runtime for CLI and MCP server.
- `axum`: For implementing the SSE/HTTP transport.
- `clap`: CLI argument parsing.
- `serde`: Serialization/Deserialization of Registry JSON.
- `fs2`: For process-level file locking.

## 3. BDD SCENARIOS (RE-31)
- **GIVEN** a second agent requests the Registry lock while a first agent still holds it, **WHEN** the second agent waits, **THEN** it shall eventually acquire the lock or timeout.
- **GIVEN** the parent CLI process terminates unexpectedly, **WHEN** a Furnace process is running, **THEN** the Furnace shall detect the closed pipe and exit gracefully.
- **GIVEN** a Smith agent in a task workspace attempts to read a file in `forge/registry/`, **WHEN** the access is requested, **THEN** the system shall return a permission error.
- **GIVEN** port 3000 is occupied, **WHEN** `forge furnace` starts, **THEN** the system shall automatically find an alternative port or fail with a descriptive error.

## 4. SUCCESS CRITERIA
- `forge init` creates a functional Forge environment.
- Registry updates are proven to be atomic via stress tests.
- 100% line coverage for the infrastructure core (RE-4).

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

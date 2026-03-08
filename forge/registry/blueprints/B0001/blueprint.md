# B0001: INFRASTRUCTURE FOUNDATION
Status: VERIFIED

## 1. ARCHITECTURAL ROLE
This blueprint defines the "Primordial Infrastructure" of Forge. It provides the CLI entry point, the background MCP server (The Furnace), and the atomic registry operations required for all other agents to function. It establishes the Rust-based multi-crate workspace and the initial command suite. Ubiquitous: The system shall be delivered as a single binary.

## 2. VERIFICATION-FIRST DESIGN

### 2.1 Edge Case Catalog
- **Lock Contention:** Multiple processes (CLI, Furnace, sub-agents) competing for the Registry lock.
    - **GIVEN** two agents attempt to write to the Registry simultaneously,
    - **WHEN** the second agent requests the lock while the first still holds it,
    - **THEN** the second agent SHALL wait until the first release the lock or the timeout expires.
- **Detached Furnace:** The background Furnace process losing connection.
    - **GIVEN** a running Furnace process,
    - **WHEN** the parent CLI process terminates unexpectedly,
    - **THEN** the Furnace SHALL detect the closed pipe and exit gracefully.
- **Isolation Breach:**
    - **GIVEN** a Smith agent in a task workspace,
    - **WHEN** it attempts to read a file in `forge/registry/`,
    - **THEN** the system SHALL return a permission error.
- **Port Collision:** The default SSE port (3000) being occupied.
    - **GIVEN** port 3000 is occupied by another service,
    - **WHEN** `forge furnace` starts,
    - **THEN** it SHALL automatically find an alternative port or fail with a descriptive error.

### 2.2 Provable Properties (Invariants)
- Ubiquitous: **Lock Safety:** The system shall ensure no Registry file is opened for writing without first acquiring the `AtomicTransaction` file lock.
- Ubiquitous: **Traceable Execution:** The system shall ensure every command that modifies the Registry results in at least one entry in the `audit.log`.
- Ubiquitous: **Workspace Isolation:** The system shall ensure no task pulse has write access to the `.git` directory or the `forge/registry` directory (except through the mandated MCP tools).
- Ubiquitous: **Embedded Integrity:** The system shall ensure the `forge` binary always includes a valid set of Recipes and Assets, verified via internal checksums or unit tests during build.

## 3. TECHNICAL DESIGN
- Ubiquitous: **Single Binary Architecture:**
 The system shall ensure the `forge` binary contains both the CLI logic and the MCP server (The Furnace). A hidden subcommand `forge furnace` shall be used by the Smart Launcher to start the toolset.
- Ubiquitous: **Smart Launcher:** The system shall use `tokio::process` to manage The Furnace as a detached background process.
- Ubiquitous: **MCP Server (SSE):** The system shall ensure The Furnace implements the `Model Context Protocol` using **SSE (Server-Sent Events) over HTTP** as the transport layer to allow multiple concurrent agent sessions.
- Ubiquitous: **Audit Trail:** The system shall ensure The Furnace records every MCP tool call to `forge/audit.log` including parameters, results, and duration.
- Ubiquitous: **Centralized Logic:** All Registry manipulation logic (parsing, EARS validation, and file locking) **the system shall ensure lives exclusively in the `forge-core` crate**. `forge-cli` and `the-furnace-mcp` shall act as thin wrappers around `forge-core`.
- Ubiquitous: **Atomic Transactions:** The system shall implement an `AtomicTransaction` wrapper within the `forge-core` crate that combines `flock` (process-level) and `RwLock` (thread-level) to ensure registry integrity.
- Ubiquitous: Worktree Management: The system shall execute `git worktree add` and `git worktree remove` commands to manage task isolation.

## 3. DATA STRUCTURES & INTERFACES

### 3.1 SSE Transport
Ubiquitous: The system shall ensure The Furnace exposes an HTTP endpoint (default port 3000) for SSE connections:
- `GET /sse`: Establishes the SSE stream.
- `POST /message`: Sends JSON-RPC messages to the server.

### 3.2 Atomic Transaction Wrapper
```rust
struct AtomicTransaction<T> {
    lock_file: File,
    memory_lock: RwLock<T>,
}
```

### 3.3 Registry Manifest (`manifest.json`)
```json
{
  "project": "string",
  "version": "string",
  "status": "string",
  "specifications": []
}
```

## 4. EXTERNAL DEPENDENCIES
- `tokio`: Asynchronous runtime for CLI and MCP server.
- `axum`: (Recommended) For implementing the SSE/HTTP transport.
- `clap`: CLI argument parsing.
- `serde`: Serialization/Deserialization of Registry JSON.
- `fs2`: For process-level file locking.
- `model-context-protocol`: (Or custom JSON-RPC implementation if SDK is unstable).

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
| B0001-T20 | Implement Recipe Embedding | COMPLETED |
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

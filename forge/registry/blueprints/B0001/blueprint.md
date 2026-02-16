# B0001: INFRASTRUCTURE FOUNDATION

Status: IMPLEMENTATION

## 1. ARCHITECTURAL ROLE
This blueprint defines the "Primordial Infrastructure" of Forge. It provides the CLI entry point, the background MCP server (The Furnace), and the atomic registry operations required for all other agents to function. It establishes the Rust-based multi-crate workspace and the initial command suite. **The facility shall be delivered as a single binary.**

## 2. TECHNICAL SPECIFICATION
- **Single Binary Architecture:** The `forge` binary shall contain both the CLI logic and the MCP server (The Furnace). A hidden subcommand `forge furnace` shall be used by the Smart Launcher to start the toolset.
- **Smart Launcher:** The CLI shall use `tokio::process` to manage The Furnace as a detached background process.
- **MCP Server (SSE):** The Furnace shall implement the `Model Context Protocol` using **SSE (Server-Sent Events) over HTTP** as the transport layer to allow multiple concurrent agent sessions.
- **Audit Trail:** The Furnace shall record every MCP tool call to `forge/audit.log` including parameters, results, and duration.
- **Centralized Logic:** All Registry manipulation logic (parsing, EARS validation, and file locking) **must live exclusively in the `forge-core` crate**. `forge-cli` and `the-furnace-mcp` shall act as thin wrappers around `forge-core`.
- **Atomic Transactions:** The `forge-core` crate shall implement an `AtomicTransaction` wrapper that combines `flock` (process-level) and `RwLock` (thread-level) to ensure registry integrity.
- Ubiquitous: Worktree Management: The system shall execute `git worktree add` and `git worktree remove` commands to manage task isolation.

## 3. DATA STRUCTURES & INTERFACES

### 3.1 SSE Transport
The Furnace shall expose an HTTP endpoint (default port 3000) for SSE connections:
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
| B0001-T31 | Implement Technology Stack Manifest and Environment Verification | READY |
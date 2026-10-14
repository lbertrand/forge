# B001: Stateless MCP 2.0 & Cryptographic Identity Core

## 1. OBJECTIVE
- INTENT: Satisfies S0022 by transitioning The Furnace (`furnace-mcp`) from a stateful connection-based MCP 1.x server to a stateless, OAuth 2.1 / Ed25519 token-authenticated MCP 2.0 architecture served via a single central host HTTP/SSE daemon. Completely decommissions STDIO mode and provisions per-pulse ephemeral worktree `.agents/mcp_config.json` files.
- GOAL: Eliminate connection session leaks, achieve zero-state per-request authorization, support concurrent CLI sessions (`work`, `vision`, `plan`), eliminate sandbox permission bleeding into agent jails, and cryptographically prevent role spoofing across all worker agent pulses.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
The refactoring decouples request authorization from transport sessions:
- **CLI Session Orchestrators (`work`, `vision`, `plan`)**: Generate an in-memory ephemeral Ed25519 keypair and unique `kid` (e.g. `session-work-abc123`) upon initialization. The private key signs agent JWTs; the public key is written to `.forge/_runtime/keys/<kid>.pub` and cleaned up on exit.
- **Stateless Furnace (`furnace-mcp`)**: Operates as a single central Streamable HTTP daemon on the host. Binds to an available ephemeral port (preventing port 3000 collisions) and writes `{ "pid": <pid>, "port": <port>, "started_at": <timestamp> }` directly to `.forge/_runtime/furnace.lock`. Replaces `SessionRegistry` maps with a stateless `TokenAuthenticator`. Resolves public keys in O(1) time via `kid` file lookup. Verifies token signatures and extracts `role` and `scope` directly from validated claims.
- **Worker Execution Provisioning (`RealExecutor`)**: Before launching `agy` for an agent pulse (`SMITH`, `INSPECTOR`, `AUDITOR`, `CHIEF`, `INTEGRATOR`), the executor reads the active port from `furnace.lock`, mints a persona-specific ephemeral JWT token with TTL scaled to `timeout_minutes + 15m`, and calls `provision_ephemeral_mcp_config(workspace_path, &token, furnace_url)` to write the ephemeral `.agents/mcp_config.json` in the task worktree. Cleans up or rotates the configuration upon pulse completion.
- **Decommissioning STDIO**: Removes `crates/furnace-mcp/src/stdio.rs` and the `--stdio` CLI flag. Updates `crates/forge-core/src/init/evolution.rs` to stop writing static `furnace --stdio` configurations into project roots.
- **Uniform Sandbox Hardening**: Completely removes `is_privileged` persona whitelisting in `crates/forge-core/src/sandbox/profile.rs`. With The Furnace running as a host daemon outside the sandboxes, ALL agent personas are uniformly denied direct filesystem write access to `forge/registry` and `forge/archives`. All registry mutations must proceed via authenticated MCP calls.

### 2.2 Interface Contracts (RE-29)
- **Token Verification Contract**: HTTP endpoints require a valid `Authorization: Bearer <JWT>` header containing a `kid` header claim matching an active public key in `.forge/_runtime/keys/<kid>.pub`. Returns HTTP 401 Unauthorized upon missing or invalid tokens.
- **Lockfile Contract**: `.forge/_runtime/furnace.lock` stores JSON `{ "pid": u32, "port": u16, "started_at": u64 }`. `stop` and `health` commands parse this structure to discover the daemon process and its active port.
- **Ephemeral MCP Provisioning Contract**:
  - `provision_ephemeral_mcp_config(workspace: &Path, token: &str, server_url: &str) -> Result<()>`: Atomically writes `.agents/mcp_config.json` in the workspace directory with the `Authorization: Bearer <token>` header configured for `furnace` at `http://127.0.0.1:<port>/mcp`.
  - `cleanup_ephemeral_mcp_config(workspace: &Path) -> Result<()>`: Removes the ephemeral `.agents/mcp_config.json` file.
- **MCP 2.0 Protocol Handshake**: `POST /mcp` and `GET /mcp` endpoints return `protocolVersion: "2026-07-28"` and tool capabilities without establishing in-memory session state.

### 2.3 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- Key Storage: Trait: `KeyStore` | Real impl: `forge_core::pure::crypto` / filesystem `.forge/_runtime/keys/` | Test double: `MockKeyStore` / `tempfile`
- Token Authenticator: Trait: `TokenValidator` | Real impl: `furnace_mcp::auth::TokenAuthenticator` | Test double: `MockTokenValidator`

### 2.4 Integration, Mounting & Routing Architecture (RE-81, RE-82)
- HTTP Router Mounting: Mount point: Axum Router (`crates/furnace-mcp/src/server.rs`) | Route/Command: `POST /mcp`, `GET /mcp`, `GET /health`, `GET /metadata` | Event/Trigger: Incoming HTTP request with `Authorization: Bearer <token>`
- CLI Orchestrator Lifecycle: Mount point: `forge-cli` Command Dispatcher (`crates/forge-cli/src/commands/work/orchestrator.rs`, `vision.rs`, `plan.rs`) | Route/Command: `forge work`, `forge vision`, `forge plan` | Event/Trigger: Command entry generates ephemeral Ed25519 keypair; exit hook removes `.pub` file
- Worker Execution Mounting: Mount point: `RealExecutor` (`crates/forge-cli/src/commands/work/worker/executor/real.rs`) | Route/Command: Worker sub-process spawn | Event/Trigger: Pre-spawn provisioning of ephemeral `.agents/mcp_config.json` with signed Bearer token; post-spawn cleanup

### 2.5 Hyrum's Law Awareness
- Dynamic Ephemeral Port Allocation: By binding port 0 (or allocating an ephemeral port) and writing it to `furnace.lock`, Furnace never conflicts with local web dev servers, Playwright instances, or concurrent Forge workspaces.
- Key ID (`kid`) Multi-Session Concurrency: Public keys are stored by unique `kid` in `.forge/_runtime/keys/<kid>.pub`, enabling O(1) file lookup without iterating across keys or relying on connection IDs.
- Multi-Persona Task Isolation: Personas executing in the same task worktree run with distinct per-pulse JWT tokens, preventing identity bleed across pulses.
- Clean Host Repositories: Ditching root-level `.agents/mcp_config.json` prevents manual developer `agy` sessions from accidentally spawning unmanaged `furnace` subprocesses.

### 2.6 External Dependencies (RE-35)
- `ed25519-dalek` / `ring`: Lightweight zero-allocation signature verification in Rust.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- Concurrent Sessions: GIVEN concurrent `forge work` and `forge plan` sessions WHEN requests arrive at Furnace THEN Furnace uses the JWT `kid` header to resolve the correct public key in O(1) time without key iteration.
- Sequential Persona Pulses in Same Worktree: GIVEN a task worktree where `SMITH` completes and `CHIEF` begins WHEN `CHIEF` executes THEN `RealExecutor` rotates `.agents/mcp_config.json` with `CHIEF`'s token, and Furnace validates `role: Chief`.
- Tampered Token: GIVEN an agent that modifies its JWT payload from `role: Smith` to `role: Chief` WHEN it issues a tool request THEN signature validation fails and returns HTTP 401 Unauthorized.
- Missing Public Key: GIVEN an HTTP request with an unknown `kid` WHEN evaluated by Furnace THEN Furnace returns HTTP 401 Unauthorized without crashing.

### 3.2 Provable Properties (Invariants)
- P-1 (Role Immutability): `AgentRole` evaluation for any tool call is strictly a function of the verified cryptographic signature in the JWT Bearer token, invariant to request body parameters.
- P-2 (Zero Session Leak): Memory footprint of `furnace-mcp` remains O(1) relative to total active or historical agent connections.
- P-3 (Zero Sandbox Bleed): Sandboxed agents communicate over localhost HTTP to the host daemon; agent sandboxes have zero direct write permissions to `forge/registry/`.

## 4. SUCCESS CRITERIA
- `furnace-mcp` compiles without `SessionRegistry`, in-memory session maps, or `stdio.rs`.
- HTTP requests without valid Ed25519 JWT Bearer tokens return HTTP 401.
- Each persona in a multi-pulse task execution receives a distinct ephemeral JWT token in its worktree `.agents/mcp_config.json`.
- Multi-session concurrent execution (`work`, `vision`, `plan`) succeeds via `kid` resolution.
- Full workspace test suite passes with zero regressions.

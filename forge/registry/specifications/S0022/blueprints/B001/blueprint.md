# B001: Stateless MCP 2.0 & Cryptographic Identity Core

## 1. OBJECTIVE
- INTENT: Satisfies S0022 by transitioning The Furnace (`furnace-mcp`) from a stateful connection-based MCP 1.x server to a stateless, OAuth 2.1 / Ed25519 token-authenticated MCP 2.0 architecture with OS process environment enforcement and interactive `Foreman` fallback for STDIO mode.
- GOAL: Eliminate connection session leaks, achieve zero-state per-request authorization, support concurrent CLI sessions (`work`, `vision`, `plan`), and cryptographically prevent role spoofing across all worker agent pulses.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
The refactoring decouples request authorization from transport sessions:
- **CLI Session Orchestrators (`work`, `vision`, `plan`)**: Generate an in-memory ephemeral Ed25519 keypair and unique `kid` (e.g. `session-work-abc123`) upon initialization. The private key signs agent JWTs; the public key is written to `.forge/_runtime/keys/<kid>.pub` and cleaned up on exit.
- **Stateless Furnace (`furnace-mcp`)**: Replaces `SessionRegistry` maps with a stateless `TokenAuthenticator`. Resolves public keys in O(1) time via `kid` file lookup. For STDIO calls, extracts `AgentRole` directly from `FORGE_AGENT_ROLE` when set, defaulting to `AgentRole::Foreman` for manual `agy` shell sessions.

### 2.2 Interface Contracts (RE-29)
- **Token Verification Contract**: HTTP endpoints require a valid `Authorization: Bearer <JWT>` header containing a `kid` header claim matching an active public key in `.forge/_runtime/keys/<kid>.pub`. Returns HTTP 401 Unauthorized upon missing or invalid tokens.
- **STDIO Fallback Contract**: STDIO requests extract `AgentRole` and `scope` from `FORGE_AGENT_ROLE` and `FORGE_TASK_SCOPE`, defaulting to `AgentRole::Foreman` when `FORGE_AGENT_ROLE` is absent.
- **MCP 2.0 Protocol Handshake**: `initialize` RPC method returns `protocolVersion: "2026-07-28"` and tool capabilities without establishing in-memory session state.

### 2.3 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- Key Storage: Trait: `KeyStore` | Real impl: `forge_core::pure::crypto` / filesystem `.forge/_runtime/keys/` | Test double: `MockKeyStore` / `tempfile`
- Token Authenticator: Trait: `TokenValidator` | Real impl: `furnace_mcp::auth::TokenAuthenticator` | Test double: `MockTokenValidator`

### 2.4 Integration, Mounting & Routing Architecture (RE-81, RE-82)
- HTTP Router Mounting: Mount point: Axum Router (`crates/furnace-mcp/src/server.rs`) | Route/Command: `POST /messages`, `POST /initialize`, `GET /health`, `GET /metadata` | Event/Trigger: Incoming HTTP request with `Authorization: Bearer <token>`
- STDIO Loop Mounting: Mount point: STDIO Event Loop (`crates/furnace-mcp/src/stdio.rs`) | Route/Command: Line-delimited JSON-RPC via stdin | Event/Trigger: Stdin line read with process environment role resolution
- CLI Orchestrator Lifecycle: Mount point: `forge-cli` Command Dispatcher (`crates/forge-cli/src/commands/work/orchestrator.rs`, `vision.rs`, `plan.rs`) | Route/Command: `forge work`, `forge vision`, `forge plan` | Event/Trigger: Command entry generates ephemeral Ed25519 keypair; exit hook removes `.pub` file
- Worker Execution Mounting: Mount point: `RealExecutor` (`crates/forge-cli/src/commands/work/worker/executor/real.rs`) | Route/Command: Worker sub-process spawn | Event/Trigger: Subprocess injection with signed Bearer token

### 2.5 Hyrum's Law Awareness
- Key ID (`kid`) Multi-Session Concurrency: Public keys are stored by unique `kid` in `.forge/_runtime/keys/<kid>.pub`, enabling O(1) file lookup without iterating across keys or relying on connection IDs.
- Interactive Shell Fallback: Manual `agy` CLI sessions launched directly in terminal without `FORGE_AGENT_ROLE` automatically resolve to `AgentRole::Foreman` to prevent blocking interactive developer workflows.

### 2.6 External Dependencies (RE-35)
- `ed25519-dalek` / `ring`: Lightweight zero-allocation signature verification in Rust.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- Concurrent Sessions: GIVEN concurrent `forge work` and `forge plan` sessions WHEN requests arrive at Furnace THEN Furnace uses the JWT `kid` header to resolve the correct public key in O(1) time without key iteration.
- Manual Shell Session: GIVEN a user running `agy` manually in terminal without `FORGE_AGENT_ROLE` WHEN tool calls execute over STDIO THEN Furnace resolves role as `AgentRole::Foreman`.
- Tampered Token: GIVEN an agent that modifies its JWT payload from `role: Smith` to `role: Chief` WHEN it issues a tool request THEN signature validation fails and returns HTTP 401 Unauthorized.
- Missing Public Key: GIVEN an HTTP request with an unknown `kid` WHEN evaluated by Furnace THEN Furnace returns HTTP 401 Unauthorized without crashing.

### 3.2 Provable Properties (Invariants)
- P-1 (Role Immutability): `AgentRole` evaluation for any tool call is strictly a function of the verified cryptographic signature (HTTP), spawn environment (STDIO), or default interactive fallback (`Foreman`), invariant to request body parameters.
- P-2 (Zero Session Leak): Memory footprint of `furnace-mcp` remains O(1) relative to total active or historical agent connections.

## 4. SUCCESS CRITERIA
- `furnace-mcp` compiles without `SessionRegistry` or in-memory session maps.
- HTTP requests without valid Ed25519 JWT Bearer tokens return HTTP 401.
- Multi-session concurrent execution (`work`, `vision`, `plan`) succeeds via `kid` resolution.
- Manual interactive shell sessions fall back to `Foreman` role cleanly.
- Full workspace test suite passes with zero regressions.

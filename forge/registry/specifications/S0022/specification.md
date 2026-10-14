# S0022: Stateless MCP 2.0 & Cryptographic Identity Enforcement

## 1. STATEMENT OF INTENT
- INTENT: Transition The Furnace (`furnace-mcp`) to a stateless, OAuth 2.1 / Ed25519 token-authenticated MCP 2.0 architecture served via a single central HTTP/SSE host daemon. Completely decommission STDIO mode and eliminate static `.agents/mcp_config.json` in project roots.
- SCOPE: Covers `furnace-mcp` HTTP protocol request handling, Key ID (`kid`) token signature verification, removal of in-memory `SessionRegistry` maps, decommissioning of STDIO mode (`stdio.rs`), per-pulse ephemeral token minting and ephemeral worktree `.agents/mcp_config.json` injection in `forge-cli`, and multi-session key management.
- GOAL: Eliminate connection session leaks, achieve zero-state per-request authorization, support concurrent CLI sessions (`work`, `vision`, `plan`), completely eliminate agent sandbox permission bleed, and cryptographically prevent role spoofing across all worker agent pulses.
- CLOSED LOOP (RE-79): CLI pulse triggers agent -> ephemeral token minted for persona -> ephemeral worktree MCP config provisioned -> agent connects to central Furnace daemon over HTTP -> Ed25519 signature & role claims verified -> stateless tool execution & RBAC enforcement -> response & audit log.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Core Capabilities
- Ubiquitous: The Furnace SHALL handle every incoming MCP tool invocation independently over Streamable HTTP (`POST /mcp`, `GET /mcp`) without requiring prior connection handshakes or `Mcp-Session-Id` header tracking.
- State-driven: WHILE verifying an HTTP MCP 2.0 tool request, the system SHALL extract the Key ID (`kid`) claim from the JWT header and verify the signature using `.forge/_runtime/keys/<kid>.pub` in O(1) time.
- Unwanted: IF an incoming HTTP request does not contain a valid `Authorization: Bearer <token>` header with a matching `kid` public key, the system SHALL return an HTTP 401 Unauthorized status.
- Unwanted: IF an agent attempts to override its role via JSON-RPC request body metadata (`_meta`), the system SHALL reject or ignore the payload override in favor of the cryptographically verified role claim.
- Event-driven: WHEN any CLI session (`work`, `vision`, `plan`) initializes, the orchestrator SHALL generate an in-memory ephemeral Ed25519 keypair and assign a unique `kid`.
- Ubiquitous: The orchestrator SHALL write only its Public Key to `.forge/_runtime/keys/<kid>.pub` and retain the Private Signing Key in CLI memory.
- Event-driven: WHEN the CLI session terminates, the orchestrator SHALL delete its `.pub` file from `.forge/_runtime/keys/`.
- Event-driven: WHEN launching The Furnace host daemon, the system SHALL bind to an open ephemeral port (or configured port) and write structured runtime state (`pid`, `port`, `started_at`) into `.forge/_runtime/furnace.lock`.
- Event-driven: WHEN `RealExecutor` dispatches a worker agent pulse (`SMITH`, `INSPECTOR`, `AUDITOR`, `CHIEF`, `INTEGRATOR`), the orchestrator SHALL read the active port from `furnace.lock`, mint a fresh JWT token with TTL scaled to `timeout_minutes + 15m`, and provision an ephemeral `.agents/mcp_config.json` in the worker's target workspace directory pointing to `http://127.0.0.1:<port>/mcp`.
- Event-driven: WHEN a worker agent pulse completes, the ephemeral `.agents/mcp_config.json` SHALL be cleaned up or rotated for the subsequent persona.
- Ubiquitous: `forge init` and project evolution SHALL NOT create or maintain a static `furnace --stdio` entry in the repository root's `.agents/mcp_config.json`.

### 2.2 Operational Lifecycle (RE-80)
- Event-driven: WHEN an MCP session begins, the system SHALL provision ephemeral Ed25519 cryptographic keys and initialize verification tables.
- Ubiquitous: The system SHALL provide persistent access via `forge status` and key-directory inspection to verify active cryptographic session identities.
- State-driven: WHILE stateless tool requests arrive, the system SHALL maintain request-level authentication status and cryptographic verification health.
- Unwanted: IF key verification fails or session keys expire, the system SHALL revoke access, delete stale public keys, and provide re-authentication diagnostics.

### 2.3 Observable Presentation / Consumer Interface (RE-79)
- Event-driven: WHEN MCP requests are processed, the system SHALL return verified responses to the client and stream identity-tagged audit logs.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Dynamic Port & Clashes: GIVEN concurrent web servers or test suites on port 3000 WHEN Furnace starts THEN it binds an ephemeral port and writes it to `furnace.lock`, preventing all port collisions.
- Concurrent Sessions: GIVEN concurrent `forge work` and `forge plan` commands WHEN requests arrive at Furnace THEN Furnace uses the JWT `kid` header to resolve the correct public key without key iteration.
- Multi-Persona Task Pulses: GIVEN a worktree reused across `SMITH`, `INSPECTOR`, `AUDITOR`, and `CHIEF` WHEN each persona executes THEN `RealExecutor` provisions a distinct ephemeral JWT token and MCP config per pulse, enforcing strict persona isolation.
- Long-Running Task Token Expiration: GIVEN a pulse execution taking 50 minutes WHEN tool calls execute near pulse completion THEN the token remains valid due to `timeout_minutes + 15m` expiration scaling.
- Tampered Token: GIVEN an agent that modifies its JWT payload from `role: Smith` to `role: Chief` WHEN it issues a tool request THEN signature validation fails and returns 401 Unauthorized.
- Ditched STDIO: GIVEN a user running `agy` manually in the repository root outside `forge` WHEN tool calls are queried THEN no `furnace --stdio` subprocess is spawned; Furnace is strictly driven by `forge` orchestrator sessions.

### 3.2 Provable Properties (Invariants)
- P-1 (Role Immutability): `AgentRole` evaluation for any tool call is strictly a function of the verified cryptographic signature in the JWT Bearer token, invariant to request body parameters.
- P-2 (Zero Session Leak): Memory footprint of `furnace-mcp` remains O(1) relative to total active or historical agent connections.
- P-3 (Zero Sandbox Permission Bleed & Uniform Sandboxing): The central Furnace host daemon operates with host-level privileges outside of agent sandboxes; `is_privileged` role whitelisting in `profile.rs` is completely removed, and ALL agent sandboxes uniformly deny direct filesystem writes to `forge/registry/` and `forge/archives/`. All state transitions and registry mutations occur exclusively through authenticated Furnace MCP calls.
- P-4 (Port Non-Interference): The Furnace daemon does not conflict with developer workspace services or web servers running on standard development ports.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Distributing `furnace-mcp` across multiple cloud nodes (kept local to developer workspace).
- Non-Goal: Implementing full OAuth 2.1 authorization server UI/web login flow (ephemeral JWT issuance by Governor CLI is sufficient).
- Non-Goal: Supporting legacy STDIO transport in Furnace (completely replaced by central HTTP/SSE daemon).

### 4.2 Technical Constraints (RE-35)
- Crypto Library: Uses `ed25519-dalek` or `jsonwebtoken` crate for lightweight Rust signature verification.
- Key Storage: Public keys stored in `.forge/_runtime/keys/<kid>.pub`.

### 4.3 Architectural Rationale
- Selected Approach: Central HTTP/SSE Host Daemon with Ephemeral Asymmetric Cryptography (Ed25519) and Per-Pulse Worktree MCP Config Provisioning.
- Alternatives Considered: STDIO per agent process — Discarded due to sandbox jail permission bleeding, multiple process locks, and inability to cleanly isolate roles.
- Expected Consequences: Eliminates sandbox permission issues, simplifies `furnace-mcp` by removing `stdio.rs` and session registry maps, and prevents role spoofing.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- `furnace-mcp` compiles without `SessionRegistry`, session maps, or `stdio.rs`.
- HTTP requests without valid Ed25519 JWT Bearer tokens return HTTP 401.
- Each persona in a multi-pulse task execution receives a distinct ephemeral JWT token in its worktree `.agents/mcp_config.json`.
- Multi-session concurrent execution (`work`, `vision`, `plan`) succeeds via `kid` resolution.

# S0022: Stateless MCP 2.0 & Cryptographic Identity Enforcement

## 1. STATEMENT OF INTENT
- INTENT: Transition The Furnace (`furnace-mcp`) from a stateful connection-based MCP 1.x server to a stateless, OAuth 2.1 / Ed25519 token-authenticated MCP 2.0 architecture.
- SCOPE: Covers `furnace-mcp` protocol request handling, Key ID (`kid`) token signature verification, removal of in-memory `SessionRegistry` maps, process environment enforcement in STDIO mode, interactive `Foreman` fallback for manual `agy` CLI sessions, and multi-session key management in `forge-cli`.
- GOAL: Eliminate connection session leaks, achieve zero-state per-request authorization, support concurrent CLI sessions (`work`, `vision`, `plan`), and cryptographically prevent role spoofing across all worker agent pulses.
- CLOSED LOOP (RE-79): MCP tool request trigger (HTTP/STDIO) -> Ed25519 / env role identity verification -> Stateless tool execution & scope enforcement -> Cryptographically authorized tool response and audit stream.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Core Capabilities
- Ubiquitous: The Furnace SHALL handle every incoming MCP tool invocation independently without requiring prior connection handshakes or `Mcp-Session-Id` header tracking.
- State-driven: WHILE verifying an HTTP MCP 2.0 tool request, the system SHALL extract the Key ID (`kid`) claim from the JWT header and verify the signature using `.forge/_runtime/keys/<kid>.pub` in O(1) time.
- Unwanted: IF an incoming HTTP request does not contain a valid `Authorization: Bearer <token>` header with a matching `kid` public key, the system SHALL return an HTTP 401 Unauthorized status.
- State-driven: WHILE executing in STDIO mode with `FORGE_AGENT_ROLE` set, the system SHALL extract `AgentRole` and task `scope` from immutable process environment variables (`FORGE_AGENT_ROLE`, `FORGE_TASK_SCOPE`).
- Event-driven: WHEN executed in STDIO mode without `FORGE_AGENT_ROLE`, the system SHALL default to `AgentRole::Foreman`.
- Unwanted: IF an agent attempts to override its role via JSON-RPC request body metadata (`_meta`), the system SHALL reject or ignore the payload override in favor of verified identity.
- Event-driven: WHEN any CLI session (`work`, `vision`, `plan`) initializes, the orchestrator SHALL generate an in-memory ephemeral Ed25519 keypair and assign a unique `kid`.
- Ubiquitous: The orchestrator SHALL write only its Public Key to `.forge/_runtime/keys/<kid>.pub` and retain the Private Signing Key in CLI memory.
- Event-driven: WHEN the CLI session terminates, the orchestrator SHALL delete its `.pub` file from `.forge/_runtime/keys/`.

### 2.2 Operational Lifecycle (RE-80)
- Event-driven: WHEN an MCP session begins, the system SHALL provision ephemeral Ed25519 cryptographic keys and initialize verification tables.
- Ubiquitous: The system SHALL provide persistent access via `forge status` and key-directory inspection to verify active cryptographic session identities.
- State-driven: WHILE stateless tool requests arrive, the system SHALL maintain request-level authentication status and cryptographic verification health.
- Unwanted: IF key verification fails or session keys expire, the system SHALL revoke access, delete stale public keys, and provide re-authentication diagnostics.

### 2.3 Observable Presentation / Consumer Interface (RE-79)
- Event-driven: WHEN MCP requests are processed, the system SHALL return verified responses to the client and stream identity-tagged audit logs.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Concurrent Sessions: GIVEN concurrent `forge work` and `forge plan` commands WHEN requests arrive at Furnace THEN Furnace uses the JWT `kid` header to resolve the correct public key without key iteration.
- Manual Shell Session: GIVEN a user running `agy` manually in terminal without `FORGE_AGENT_ROLE` WHEN tool calls execute THEN Furnace resolves role as `AgentRole::Foreman`.
- Tampered Token: GIVEN an agent that modifies its JWT payload from `role: Smith` to `role: Chief` WHEN it issues a tool request THEN signature validation fails and returns 401 Unauthorized.

### 3.2 Provable Properties (Invariants)
- P-1 (Role Immutability): `AgentRole` evaluation for any tool call is strictly a function of the verified cryptographic signature (HTTP), spawn environment (STDIO), or default interactive fallback (`Foreman`), invariant to request body parameters.
- P-2 (Zero Session Leak): Memory footprint of `furnace-mcp` remains O(1) relative to total active or historical agent connections.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Distributing `furnace-mcp` across multiple cloud nodes (kept local to developer workspace).
- Non-Goal: Implementing full OAuth 2.1 authorization server UI/web login flow (ephemeral JWT issuance by Governor CLI is sufficient).

### 4.2 Technical Constraints (RE-35)
- Crypto Library: Uses `ed25519-dalek` or `jsonwebtoken` crate for lightweight Rust signature verification.
- Key Storage: Public keys stored in `.forge/_runtime/keys/<kid>.pub`.

### 4.3 Architectural Rationale
- Selected Approach: Stateless Request-Response with Ephemeral Asymmetric Cryptography (Ed25519) and Key ID (`kid`) resolution.
- Alternatives Considered: Iterating over all public keys — Discarded due to O(N) performance scaling.
- Expected Consequences: Simplifies `furnace-mcp` code by removing `SessionRegistry` maps and supports concurrent CLI sessions cleanly.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- `furnace-mcp` compiles without `SessionRegistry` or session maps.
- HTTP requests without valid Ed25519 JWT Bearer tokens return HTTP 401.
- Multi-session concurrent execution (`work`, `vision`, `plan`) succeeds via `kid` resolution.
- Manual interactive shell sessions fall back to `Foreman` role cleanly.

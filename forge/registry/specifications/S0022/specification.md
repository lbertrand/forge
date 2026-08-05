# S0022: Stateless MCP 2.0 & Cryptographic Identity Enforcement

## 1. STATEMENT OF INTENT
- INTENT: Transition The Furnace (`furnace-mcp`) from a stateful connection-based MCP 1.x server to a stateless, OAuth 2.1 / Ed25519 token-authenticated MCP 2.0 architecture.
- SCOPE: Covers `furnace-mcp` protocol request handling, Key ID (`kid`) token signature verification, removal of in-memory `SessionRegistry` maps, process environment enforcement in STDIO mode, interactive `Foreman` fallback for manual `agy` CLI sessions, and multi-session key management in `forge-cli`.
- GOAL: Eliminate connection session leaks, achieve zero-state per-request authorization, support concurrent CLI sessions (`work`, `vision`, `plan`), and cryptographically prevent role spoofing across all worker agent pulses.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Protocol Statelessness & Key ID (`kid`) Routing
- Ubiquitous: The Furnace SHALL handle every incoming MCP tool invocation independently without requiring prior connection handshakes or `Mcp-Session-Id` header tracking.
- State-driven: While verifying an HTTP MCP 2.0 tool request, the system SHALL extract the Key ID (`kid`) claim from the JWT header and verify the signature using `.forge/_runtime/keys/<kid>.pub` in $\mathcal{O}(1)$ time.
- Unwanted: If an incoming HTTP request does not contain a valid `Authorization: Bearer <token>` header with a matching `kid` public key, the system SHALL return an HTTP 401 Unauthorized status.

### 2.2 Cryptographic Identity & STDIO Fallback Hierarchy
- State-driven: While executing in STDIO mode with `FORGE_AGENT_ROLE` set, the system SHALL extract `AgentRole` and task `scope` from immutable process environment variables (`FORGE_AGENT_ROLE`, `FORGE_TASK_SCOPE`).
- Event-driven: When executed in STDIO mode without `FORGE_AGENT_ROLE` (e.g. manual interactive `agy` shell session), the system SHALL default to `AgentRole::Foreman`.
- Unwanted: If an agent attempts to override its role via JSON-RPC request body metadata (`_meta`), the system SHALL reject or ignore the payload override in favor of the verified token/process identity.

### 2.3 Ephemeral Key Lifecycle & Concurrency
- Event-driven: When any CLI session (`work`, `vision`, `plan`) initializes, the orchestrator SHALL generate an in-memory ephemeral Ed25519 keypair and assign a unique `kid` (e.g. `session-work-abc123`).
- Ubiquitous: The orchestrator SHALL write only its Public Key to `.forge/_runtime/keys/<kid>.pub` and retain the Private Signing Key in CLI memory.
- Event-driven: When the CLI session terminates, the orchestrator SHALL delete its `.pub` file from `.forge/_runtime/keys/`.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- [Concurrent Sessions]: GIVEN concurrent `forge work` and `forge plan` commands WHEN requests arrive at Furnace THEN Furnace uses the JWT `kid` header to resolve the correct public key without key iteration.
- [Manual Shell Session]: GIVEN a user running `agy` manually in terminal without `FORGE_AGENT_ROLE` WHEN tool calls execute THEN Furnace resolves role as `AgentRole::Foreman`.
- [Tampered Token]: GIVEN an agent that modifies its JWT payload from `role: Smith` to `role: Chief` WHEN it issues a tool request THEN signature validation fails and returns `401 Unauthorized`.

### 3.2 Provable Properties (Invariants)
- P-1 (Role Immutability): `AgentRole` evaluation for any tool call is strictly a function of the verified cryptographic signature (HTTP), spawn environment (STDIO), or default interactive fallback (`Foreman`), invariant to request body parameters.
- P-2 (Zero Session Leak): Memory footprint of `furnace-mcp` remains $\mathcal{O}(1)$ relative to total active or historical agent connections.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Distributing `furnace-mcp` across multiple cloud nodes (kept local to developer workspace for now).
- Non-Goal: Implementing full OAuth 2.1 authorization server UI/web login flow (ephemeral JWT issuance by Governor CLI is sufficient).

### 4.2 Technical Constraints (RE-35)
- [Crypto Library]: Uses `ed25519-dalek` or `jsonwebtoken` crate for lightweight Rust zero-allocation signature verification.
- [Key Storage]: Public keys stored in `.forge/_runtime/keys/<kid>.pub`.

### 4.3 Architectural Rationale
- Selected Approach: Stateless Request-Response with Ephemeral Asymmetric Cryptography (Ed25519) and Key ID (`kid`) resolution.
- Alternatives Considered: Iterating over all public keys (discarded due to $\mathcal{O}(N)$ performance scaling).
- Expected Consequences: Simplifies `furnace-mcp` code by removing `Arc<RwLock<HashMap<...>>>` session storage and supports concurrent CLI sessions cleanly.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- `furnace-mcp` compiles without `SessionRegistry` or `Arc<RwLock<HashMap>>` session maps.
- HTTP requests without valid Ed25519 JWT Bearer tokens return HTTP 401.
- Multi-session concurrent execution (`work`, `vision`, `plan`) succeeds via `kid` resolution.
- Manual `agy` interactive shell sessions fall back to `Foreman` role cleanly.

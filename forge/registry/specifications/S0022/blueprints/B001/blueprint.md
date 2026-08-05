# B001: Stateless MCP 2.0 & Cryptographic Identity Core

## 1. OBJECTIVE
- INTENT: Design the stateless MCP 2.0 request pipeline for `furnace-mcp` with Ed25519 Key ID (`kid`) cryptographic token verification for HTTP alongside OS process environment isolation & `Foreman` fallback for STDIO.
- GOAL: Eliminate in-memory session maps (`SessionRegistry`), support concurrent CLI sessions (`work`, `vision`, `plan`), and prevent role spoofing across worker agent pulses.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
The refactoring decouples request authorization from transport sessions:
- **CLI Session Orchestrators (`work`, `vision`, `plan`)**: Generate an ephemeral Ed25519 keypair and unique `kid` (e.g. `session-work-abc123`). Private key signs agent JWTs; public key is written to `.forge/_runtime/keys/<kid>.pub`.
- **Stateless Furnace (`furnace-mcp`)**: Replaces `SessionRegistry` with a stateless `TokenAuthenticator`. Resolves public keys in $\mathcal{O}(1)$ time via `kid` file lookup. For STDIO calls, uses `FORGE_AGENT_ROLE` env or falls back to `Foreman`.

### 2.2 Interface Contracts (RE-29)
- **Token Verification Contract**: HTTP endpoints REQUIRE a valid `Authorization: Bearer <JWT>` header containing a `kid` claim matching an active public key in `.forge/_runtime/keys/`.
- **STDIO Fallback Contract**: STDIO requests extract `AgentRole` from `FORGE_AGENT_ROLE` when present, defaulting to `AgentRole::Foreman` for manual developer shell sessions (`agy`).

### 2.3 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- **Crypto Operations**: Handled via `ed25519-dalek` / `jsonwebtoken` crates.
- **Key Store**: Public keys managed in `.forge/_runtime/keys/`.

### 2.4 Hyrum's Law Awareness & Architectural Discoveries
- **Key ID (`kid`) Multi-Session Concurrency**: Solves concurrent session key resolution by storing public keys by `kid` in `.forge/_runtime/keys/`, enabling $\mathcal{O}(1)$ lookup without looping over keys.
- **Interactive Shell Fallback**: Solves manual `agy` execution by falling back to `AgentRole::Foreman` when `FORGE_AGENT_ROLE` is absent in shell environment.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- [Key ID Lookup]: GIVEN a request with JWT header `{"kid": "plan-99"}` WHEN received by Furnace THEN Furnace directly loads `.forge/_runtime/keys/plan-99.pub` and verifies the signature in $\mathcal{O}(1)$ time.
- [Manual `agy` Execution]: GIVEN `agy` launched directly in shell without `FORGE_AGENT_ROLE` WHEN tool calls run over STDIO THEN Furnace resolves role to `Foreman`.

### 3.2 Provable Properties (Invariants)
- P-1 (Role Immutability): `AgentRole` is strictly determined by verified JWT signature, spawn environment, or `Foreman` fallback.
- P-2 (Zero Session Leak): `furnace-mcp` memory usage remains $\mathcal{O}(1)$ relative to total connection requests.

## 4. SUCCESS CRITERIA
- `cargo test --package furnace-mcp` passes without `SessionRegistry`.
- Integration tests confirm HTTP requests with valid `kid` JWT Bearer tokens succeed, and missing/invalid tokens return HTTP 401.
- Manual `agy` interactive sessions default to `Foreman` role cleanly.

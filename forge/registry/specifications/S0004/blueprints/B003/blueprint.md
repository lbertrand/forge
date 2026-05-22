# S0004-B003: Anvil Integration & Hardening

## 1. Technical Design (ADR)

### 1.1 Context & Intent
With the foundation selected and the PoC proven (B002), we will now perform the full migration of the Forge orchestration layer to the native Anvil engine.

### 1.2 Decision: Unified Audit & Stagnation Detection
We will implement a unified audit system that captures every reasoning turn, tool call, and internal state transition. Stagnation detection will be built into the core loop to prevent infinite loops and wasting tokens.

### 1.3 Decision: CLI Launcher Migration
The existing subcommands (`vision`, `plan`, `work`) will be refactored to use the native Anvil engine instead of spawning external processes. This ensures a consistent, zero-dependency experience.

### 1.4 Consequences
- Full removal of external CLI dependency.
- Faster pulse initialization (no binary startup overhead).
- Richer audit traces for debugging.

## 2. Implementation Plan (Tasks)

- **T25: Selected Engine Integration**: Integrate the selected library into `forge-core` and implement the Forge Protocol wrapper.
- **T26: Unified Audit & Stagnation Detection**: Implement real-time streaming to `audit.log` and the cognitive stagnation check.
- **T27: Migrate CLI Launchers**: Refactor `vision`, `plan`, and `work` subcommands to use the native engine.

## 3. Edge Case Catalog (BDD)

### 3.1 Token Limit Reached
- **GIVEN** A long-running pulse
- **WHEN** The LLM token limit or turn limit is reached
- **THEN** The Anvil SHALL gracefully checkpoint the state and report a `Stagnation` or `ResourceExhausted` error.

### 3.2 Protocol Breach Attempt
- **GIVEN** A native engine agent
- **WHEN** It attempts an unwhitelisted tool call
- **THEN** The Forge Protocol Wrapper SHALL block the call and inject a protocol violation message into the agent's context.

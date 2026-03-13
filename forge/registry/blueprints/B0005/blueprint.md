# B0005: AGENT AUTONOMY (THE ANVIL)
Status: IMPLEMENTATION

## 1. ARCHITECTURAL ROLE
This blueprint defines the transition from external-agent dependencies (`gemini`) to a fully self-contained software manufacturing facility. It focuses on implementing **The Anvil**, a native Rust-based cognitive execution engine, and refactoring all facility subcommands into autonomous Agent Launchers.

## 2. VERIFICATION-FIRST DESIGN

### 2.1 Edge Case Catalog
- Event-driven: When an Anvil agent pulse fails to produce a tool call or a final verdict within the `max_turns` limit, the system shall terminate the pulse and return a `MaxTurnsExceeded` error to the Foreman.
- Event-driven: When a request to an external LLM provider does not respond within the configured timeout, the system shall retry with exponential backoff or fail the pulse with a `ProviderUnavailable` error.
- Event-driven: When the spec name for a sub-agent spawn does not exist in `forge/assets/specs/`, the system shall abort the spawn and log a `SpecNotFound` error in the audit trail.

### 2.2 Provable Properties (Invariants)
- Ubiquitous: The system shall ensure the Anvil strictly adheres to the persona and tool restrictions defined in the agent's Spec (.md).
- Ubiquitous: The system shall ensure every Anvil agent pulse terminates with a verdict or a timeout.
- Ubiquitous: The system shall ensure no API keys or provider secrets are ever exposed in the Anvil's reasoning logs or the `audit.log`.

## 3. TECHNICAL DESIGN
- Ubiquitous: The system shall implement the native LLM orchestration loop in `forge-core`.
- Ubiquitous: The system shall provide a standardized interface for loading Specs and executing personas.
- Ubiquitous: The system shall refactor existing Rust orchestration logic into "Launchers" that spawn cognitive agents.
- Ubiquitous: The system shall implement a standardized registry-driven agent dispatch mechanism accessible via the Anvil.

## 4. DATA STRUCTURES & INTERFACES

### 4.1 Anvil Pulse Context
```rust
pub struct AnvilPulse {
    pub agent_id: String,
    pub spec: String,
    pub max_turns: u32,
    pub history: Vec<Message>,
}
```

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0005-T01 | Implement Centralized Subagent Spawning and Robust Spec Loading | COMPLETED |
| B0005-T02 | Agentize the Facility Governor | PENDING |
| B0005-T03 | Refactor forge vision to Agent Launcher | PENDING |
| B0005-T04 | Refactor forge plan to Agent Launcher | PENDING |
| B0005-T05 | Refactor forge review to Agent Launcher | PENDING |
| B0005-T06 | Refactor forge sync to Agent Launcher | PENDING |
| B0005-T07 | Refactor forge merge to Integrator Launcher | PENDING |
| B0005-T08 | Enable Subagent Feedback and Enforce Foreman Delegation Protocol | COMPLETED |
| B0005-T09 | Implement Asynchronous Subagent Management | DEPRECATED |
| B0005-T10 | Implement Agent-led HITL Approval Gate | PENDING |
| B0005-T11 | Implement Autonomous Conflict Resolution (RE-32) | PENDING |

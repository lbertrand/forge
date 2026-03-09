# B0005: AGENT AUTONOMY (THE ANVIL)
Status: IMPLEMENTATION

## 1. ARCHITECTURAL ROLE
This blueprint defines the transition from external-agent dependencies (`goose`) to a fully self-contained software manufacturing facility. It focuses on implementing **The Anvil**, a native Rust-based cognitive execution engine, and refactoring all facility subcommands into autonomous Agent Launchers.

## 2. VERIFICATION-FIRST DESIGN

### 2.1 Edge Case Catalog
- **Reasoning Loop:** The Anvil Engine enters an infinite reasoning cycle.
    - **GIVEN** an Anvil agent pulse,
    - **WHEN** the agent fails to produce a tool call or a final verdict within the `max_turns` limit,
    - **THEN** the system SHALL terminate the pulse and return a `MaxTurnsExceeded` error to the Foreman.
- **Provider Timeout:** The LLM provider fails to respond.
    - **GIVEN** a request to an external LLM provider,
    - **WHEN** the provider does not respond within the configured timeout,
    - **THEN** the system SHALL retry with exponential backoff or fail the pulse with a `ProviderUnavailable` error.
- **Recipe Mismatch:** 
    - **GIVEN** a request to spawn a sub-agent with a specific recipe,
    - **WHEN** the recipe name does not exist in `forge/assets/recipes/`,
    - **THEN** the system SHALL abort the spawn and log a `RecipeNotFound` error in the audit trail.

### 2.2 Provable Properties (Invariants)
- Ubiquitous: **Persona Preservation:** The system shall ensure the Anvil strictly adheres to the persona and tool restrictions defined in the agent's Recipe (.yaml).
- Ubiquitous: **Execution Finality:** The system shall ensure every Anvil agent pulse terminates with a verdict or a timeout.
- Ubiquitous: **Zero Exposure:** The system shall ensure no API keys or provider secrets are ever exposed in the Anvil's reasoning logs or the `audit.log`.

## 3. TECHNICAL DESIGN
- **Anvil Engine:**
 Implement the native LLM orchestration loop in `forge-core`.
- **Persona Runner:** A standardized interface for loading Recipes and executing personas.
- **Agent Launchers:** Refactor existing Rust orchestration logic into "Launchers" that spawn cognitive agents.
- **Governor Dispatch Interface:** Implement a standardized registry-driven agent dispatch mechanism accessible via the Anvil.

## 4. DATA STRUCTURES & INTERFACES

### 4.1 Anvil Pulse Context
```rust
pub struct AnvilPulse {
    pub agent_id: String,
    pub recipe: String,
    pub max_turns: u32,
    pub history: Vec<Message>,
}
```

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0005-T01 | Implement Centralized Subagent Spawning and Robust Recipe Loading | COMPLETED |
| B0005-T02 | Agentize the Facility Governor | PENDING |
| B0005-T03 | Refactor forge vision to Agent Launcher | PENDING |
| B0005-T04 | Refactor forge plan to Agent Launcher | PENDING |
| B0005-T05 | Refactor forge review to Agent Launcher | PENDING |
| B0005-T06 | Refactor forge sync to Agent Launcher | PENDING |
| B0005-T07 | Refactor forge merge to Integrator Launcher | PENDING |
| B0005-T08 | Enable Subagent Feedback and Enforce Foreman Delegation Protocol | COMPLETED |
| B0005-T09 | Implement Asynchronous Subagent Management | PENDING |
| B0005-T10 | Implement Agent-led HITL Approval Gate | PENDING |
| B0005-T11 | Implement Autonomous Conflict Resolution (RE-32) | PENDING |

# B0005: AGENT AUTONOMY (THE ANVIL)
Status: IMPLEMENTATION

## 1. ARCHITECTURAL ROLE
This blueprint defines the transition from external-agent dependencies (`goose`) to a fully self-contained software manufacturing facility. It focuses on implementing **The Anvil**, a native Rust-based cognitive execution engine, and refactoring all facility subcommands into autonomous Agent Launchers.

## 2. VERIFICATION-FIRST DESIGN

### 2.1 Edge Case Catalog
- **Reasoning Loop:** The Anvil Engine enters an infinite reasoning cycle or fails to reach a termination state.
- **Provider Timeout:** The LLM provider (Gemini, OpenAI, etc.) fails to respond during a critical TDD pulse.
- **Recipe Mismatch:** An agent launcher attempts to use a recipe that is incompatible with the Anvil's persona runner.
- **Context Truncation:** The Anvil fails to correctly manage the context window, leading to loss of critical task instructions.

### 2.2 Provable Properties (Invariants)
- Ubiquitous: **Persona Preservation:** The system shall ensure the Anvil strictly adheres to the persona and tool restrictions defined in the agent's Recipe (.yaml).
- Ubiquitous: **Execution Finality:** The system shall ensure every Anvil agent pulse terminates with a verdict or a timeout.
- Ubiquitous: **Zero Exposure:** The system shall ensure no API keys or provider secrets are ever exposed in the Anvil's reasoning logs or the `audit.log`.

## 3. TECHNICAL SPECIFICATION
- **Anvil Engine:** Implement the native LLM orchestration loop in `forge-core`.
- **Persona Runner:** A standardized interface for loading Recipes and executing personas.
- **Agent Launchers:** Refactor existing Rust orchestration logic into "Launchers" that spawn cognitive agents.
- **Subagent Interface:** Implement a standardized `subagent` tool accessible via the Anvil.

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

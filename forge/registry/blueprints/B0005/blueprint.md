# B0005: AGENT AUTONOMY (THE ANVIL)
Status: IMPLEMENTATION

## 1. OBJECTIVE
This blueprint defines the transition from external-agent dependencies (the `gemini` binary) to a fully self-contained software manufacturing facility. It focuses on implementing **The Anvil**, a native Rust-based cognitive execution engine, and refactoring all facility subcommands into autonomous Agent Launchers, as specified in Specification S0005.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
The system implements **The Anvil Engine** within the `forge-core` crate, providing a native Rust-based cognitive execution loop that:
- **Native Execution Loop:** Executes a stateful, multi-turn reasoning and tool-calling loop that strictly adheres to the persona and tool restrictions defined in an Agent's Spec (.md).
- **Unified Persona Runner:** Abstracts the underlying LLM providers (e.g., Google Gemini, OpenAI, Anthropic) via a standardized interface for sending prompts and receiving tool calls.
- **Agent Launchers:** Refactors existing hardcoded Rust orchestration logic into specialized launchers (Vision, Plan, Review, Sync, Merge) that spawn cognitive agents to perform their respective duties.
- **Registry-Driven Dispatch:** Implements a mechanism where the facility's state transitions are managed by agents reasoning about and updating the Registry Floor.

### 2.2 Provable Properties (Invariants)
- **P-1 (Spec Compliance)**: The Anvil Engine shall strictly enforce the tool restrictions and persona constraints defined in the agent's Spec (.md).
- **P-2 (Traceable Decisioning)**: Every decision made by the Anvil Engine shall be recorded in the `audit.log` with the associated prompt and response.

### 2.3 External Dependencies
- `rig` / `async-openai`: LLM SDKs used for standardized provider integration.
- `tokio`: Used for asynchronous agent execution, concurrency management, and timeout enforcement.
- `serde`: Used for the serialization and deserialization of agent history, pulse contexts, and Registry interactions.

## 3. BDD SCENARIOS (RE-31)
- **Max Turns Enforcement:** GIVEN an Anvil agent pulse WHEN it fails to produce a final verdict or necessary tool call within the `max_turns` limit THEN the system SHALL terminate the pulse and return a `MaxTurnsExceeded` error to the Foreman.
- **Provider Timeout Handling:** GIVEN a request to an external LLM provider WHEN the provider does not respond within the configured timeout period THEN the system SHALL retry with exponential backoff or fail the pulse with a `ProviderUnavailable` error.
- **Missing Spec Safeguard:** GIVEN a sub-agent spawn request WHEN the specified spec name does not exist in `forge/assets/specs/` THEN the system SHALL abort the spawn attempt and log a `SpecNotFound` error in the audit trail.

## 4. SUCCESS CRITERIA
- The native Anvil Engine can successfully complete a TDD pulse autonomously without external binary dependencies.
- All core facility subcommands are refactored into agent-led launchers.
- 100% adherence to agent persona constraints and tool restrictions is verified during execution.
- Successful implementation of a provider-agnostic execution interface in `forge-core`.

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0005-T01 | Implement Centralized Subagent Spawning and Robust Spec Loading | COMPLETED |
| B0005-T02 | Agentize the Facility Governor | PENDING |
| B0005-T03 | Refactor forge vision to Agent Launcher | READY |
| B0005-T04 | Refactor forge plan to Agent Launcher | READY |
| B0005-T05 | Refactor forge review to Agent Launcher | PENDING |
| B0005-T06 | Refactor forge sync to Agent Launcher | PENDING |
| B0005-T07 | Refactor forge merge to Integrator Launcher | PENDING |
| B0005-T08 | Enable Subagent Feedback and Enforce Foreman Delegation Protocol | COMPLETED |
| B0005-T09 | Implement Asynchronous Subagent Management | DEPRECATED |
| B0005-T10 | Implement Agent-led HITL Approval Gate | READY |
| B0005-T11 | Implement Autonomous Conflict Resolution (RE-32) | READY |

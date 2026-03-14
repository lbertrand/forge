# S0005: AGENT AUTONOMY (THE ANVIL)
Status: IMPLEMENTATION

## 1. STATEMENT OF INTENT
- INTENT: Define evolution from external-agent dependency to self-contained manufacturing.
- SCOPE: Implement The Anvil native Rust-based execution engine.
- GOAL: Zero-dependency autonomous reasoning and manufacturing.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 The Anvil Engine (Native Execution)
- Ubiquitous: The system shall implement a native Anvil Engine within the forge-core crate.
- Ubiquitous: The system shall provide an Anvil Engine with a stateful tool-calling loop compliant with MCP.
- Ubiquitous: The system shall provide a unified Persona Runner Interface.
- Optional: The system shall allow selection between GEMINI and ANVIL execution modes.
- Ubiquitous: The system shall support multiple LLM providers via standardized SDKs.
- Ubiquitous: The system shall use config.json to resolve API keys and parameters.
- Event-driven: When the Anvil Engine is verified, the system shall mark the gemini dependency as DEPRECATED.
- State-driven: When the facility reaches Masterpiece maturity, the system shall provide a zero-dependency executable.

### 2.2 Specialized Autonomous Agents
- Ubiquitous: The system shall implement a Facility Agent to manage the baton-passing state machine.
- Event-driven: When a task reaches APPROVED status, the Integrator Agent shall autonomously merge into main.
- Ubiquitous: The system shall implement a Janitor routine for workspace and log management.
- Ubiquitous: The system shall implement an Overseer agent to monitor the Live Unified Stream.
- Ubiquitous: The system shall implement a Toolsmith agent to author and register new MCP tools.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- Cognitive Collapse: GIVEN the Anvil Engine enters a loop of repetitive tool calls, WHEN the turn limit is reached, THEN the system SHALL detect the stagnation and terminate the pulse.
- Provider Outage: GIVEN the LLM provider is unavailable, WHEN an agent pulse is initiated, THEN the system SHALL retry with exponential backoff or fail gracefully with a descriptive error.
- Context Window Overflow: GIVEN a task with a massive codebase, WHEN it exceeds the LLM's context window, THEN the system SHALL employ summarization or task-splitting strategies.
- Persona Drift: GIVEN a sub-agent pulse, WHEN the conversation history grows large, THEN the system SHALL re-inject the Spec to prevent the agent from deviating from its role.
- Rate Limit Exhaustion: GIVEN parallel agents are active, WHEN the LLM provider's API limits are hit, THEN the system SHALL implement exponential backoff and request queuing.
- Tool Call Hallucination: GIVEN an agent attempts to call an unregistered tool, WHEN the request is processed by The Furnace, THEN the system SHALL return a tool-not-found error.

### 3.2 Provable Properties (Invariants)
- P-1 (Deterministic Reasoning): For a fixed context and seed, the Anvil Engine shall produce consistent tool-calling sequences.
- P-2 (Traceable Decisioning): Every decision made by the Anvil Engine shall be recorded in the audit.log.
- P-3 (Resource Boundary): The Anvil Engine shall never allow an agent to exceed its allocated execution time or token limit.
- P-4 (Spec Compliance): The Anvil Engine shall strictly enforce the tool restrictions and persona constraints defined in the agent's Spec.
- P-5 (Zero Leakage): No API keys or sensitive provider configuration shall ever be exposed.

## 4. SUCCESS CRITERIA
- Autonomous Implementation: The facility can successfully complete a TDD pulse using only the internal Anvil Engine.
- Zero External Dependencies: Zero reliance on external binary paths during agent execution.
- Self-Construction: Successful execution of First Pour using the Anvil engine.
- Agent Verification: Successful implementation and verification of all specialized agents.

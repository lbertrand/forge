# S0004: AGENT ORCHESTRATION (THE ANVIL)

## 1. STATEMENT OF INTENT
- INTENT: Define the evolution from external-agent dependency to self-contained, native manufacturing.
- GOAL: Transition to the "Anvil Engine," a native Rust-based execution engine that implements a stateful tool-calling loop.
- GOAL: Achieve industrial-grade reasoning with built-in stagnation detection and secrets protection.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 Provider Abstraction
- Ubiquitous: The system SHALL implement a `ProviderClient` trait in `forge-core` to abstract across LLM providers (OpenAI, Anthropic, Google).
- Ubiquitous: The client SHALL handle rate-limiting via automated jitter and exponential backoff.

### 2.2 MCP Tool Dispatching
- Ubiquitous: The system SHALL implement an `McpDispatcher` to route tool calls between the Anvil Engine and the Furnace MCP server.
- Ubiquitous: The dispatcher SHALL enforce strict schema validation for all tool parameters and results.

### 2.3 The Reasoning Loop (The Turn Loop)
- Ubiquitous: The system SHALL implement a stateful `TurnLoop` that manages agent-environment interactions.
- Ubiquitous: The system SHALL detect "Cognitive Stagnation" by monitoring for repetitive tool calls and SHALL terminate pulses that exceed the turn threshold.
- Ubiquitous: The system SHALL persist every reasoning step and tool call in the facility audit logs.

### 2.4 Persona & Context System
- Ubiquitous: The system SHALL implement a `PersonaSystem` that loads agent specifications and injects them into the prompt boundary.
- Ubiquitous: The system SHALL employ a sliding-window strategy to maintain coherence when the task context exceeds the LLM's window.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Cognitive Stagnation: GIVEN a repeating tool call loop, WHEN the turn limit is reached, THEN the pulse SHALL terminate with a `StagnationError`.
- Secrets Protection: GIVEN a tool call result containing a sensitive path, THEN the system SHALL ensure it is NOT exposed in the public reasoning logs.
- Tool Not Found: GIVEN an agent attempts to call an unregistered tool, THEN the system SHALL return a standardized `tool_not_found` error.

### 3.2 Provable Properties (Invariants)
- P-1 (Traceability): 100% of tool calls SHALL be logged with timestamps and outcomes.
- P-2 (Containment): No agent SHALL execute tools outside its mandated scope.

## 5. SUCCESS CRITERIA
- Native Manufacturing: Successful completion of a TDD pulse using only the native Anvil Engine.
- Zero External Path Dependency: Elimination of requirements for external binary paths (e.g., `gemini` CLI).

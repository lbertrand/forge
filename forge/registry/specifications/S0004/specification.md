# S0004: AGENT ORCHESTRATION (THE ANVIL)

## 1. STATEMENT OF INTENT
- INTENT: Define the evolution from external-agent dependency to self-contained, native manufacturing.
- SCOPE: Implementation of The Anvil native Rust-based execution engine and a suite of specialized agents.
- GOAL: Achieve zero-dependency native reasoning and manufacturing within the Forge facility.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 The Anvil Engine (Native Execution)
- Ubiquitous: The system SHALL implement a native Anvil Engine within the `forge-core` crate.
- Ubiquitous: The system SHALL provide a stateful tool-calling loop compliant with the Model Context Protocol (MCP).
- Ubiquitous: The system SHALL provide a unified Persona Runner Interface for all specialized agents.
- Ubiquitous: The system SHALL support multiple LLM providers via a provider-agnostic abstraction layer.
- Event-driven: When the Anvil Engine is verified, the system SHALL mark external CLI dependencies as DEPRECATED.

### 2.2 Specialized Orchestration Agents
- Ubiquitous: The system SHALL implement cognitive launchers for all facility subcommands.
- Ubiquitous: The Facility Governor SHALL prompt the Director before spawning any orchestration agent (RE-54).
- Event-driven: When a task reaches APPROVED status, the Integrator Agent SHALL prompt the Director before attempting a merge into the main branch.
- Ubiquitous: The system SHALL implement a Janitor routine for automated workspace sanitization and log rotation.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Cognitive Stagnation: GIVEN the Anvil Engine enters a loop of repetitive tool calls, WHEN the turn limit is reached, THEN the system SHALL terminate the pulse and record a stagnation error.
- Context Overflow: GIVEN a task context exceeding the LLM's window, WHEN a pulse is initiated, THEN the system SHALL employ a sliding-window or summarization strategy to maintain coherence.
- Persona Drift: GIVEN a large conversation history, WHEN the next turn is processed, THEN the system SHALL re-inject the persona specification to ensure role adherence.
- Tool Call Hallucination: GIVEN an agent attempts to call an unregistered tool, WHEN the request hits the furnace, THEN the system SHALL return a standardized `tool_not_found` error.

### 3.2 Provable Properties (Invariants)
- Ubiquitous: P-1 (Traceability): Every reasoning step and tool call produced by the Anvil Engine SHALL be persisted in the facility audit logs.
- Ubiquitous: P-2 (Containment): The Anvil Engine SHALL NOT allow an agent to execute tools outside its explicitly defined `MANDATED_FORGE_TOOLS` or `SYSTEM_TOOLS`.
- Ubiquitous: P-3 (Secrets Protection): API keys and provider credentials SHALL remain isolated in `config.json` and SHALL NOT be exposed in logs or agent prompts.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Training of custom local Large Language Models (The Anvil is an execution engine, not a training framework).
- Non-Goal: Real-time multi-agent communication outside the Registry-based baton-passing model.
- Non-Goal: Replacement of specialized domain compilers (e.g., `rustc`).

### 4.2 Technical Deviations (Technology Stack)
- **Engine:** Rust (Async/Tokio).
- **Communication:** MCP (Model Context Protocol).
- **Serialization:** `serde_json`.
- **Client:** `reqwest` for provider API interactions.

### 4.3 Alternative Exploration (Divergent Thinking)
- **Path A: Direct API Integration (Selected):** Direct implementation of provider REST APIs (OpenAI, Anthropic, Google). 
    - *Rationale:* Provides maximum control over token usage, context management, and custom tool-calling patterns while minimizing binary size.
- **Path B: Third-Party SDK Integration (LangChain/LlamaIndex):** Using existing high-level frameworks. 
    - *Discarded:* Introduces significant dependency bloat and makes it difficult to adhere to the facility's strict "Pure Core" and architectural requirements.

## 5. SUCCESS CRITERIA (RE-26)
- Native Manufacturing: The facility successfully completes a TDD pulse using only the native Anvil Engine.
- Zero External Path Dependency: Elimination of requirements for external binary paths (e.g., `gemini` CLI) during pulse execution.
- Operational Resilience: 100% recovery rate from provider rate limits via automated jitter and backoff.
- Performance: Engine overhead (pre-prompting and tool routing) adds < 50ms per turn.

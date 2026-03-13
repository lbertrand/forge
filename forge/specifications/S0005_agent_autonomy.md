# S0005: AGENT AUTONOMY (THE ANVIL)
Status: IMPLEMENTATION

## 1. STATEMENT OF INTENT
This specification defines the evolution of the Forge from an external-agent dependent framework to a fully self-contained software manufacturing facility. It outlines the requirements for **The Anvil**, a native Rust-based execution engine that will eventually replace the need for the external `gemini` binary, enabling zero-dependency autonomous reasoning.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 The Anvil Engine (Native Execution)
- Ubiquitous: The system shall implement a native Anvil Engine within the `forge-core` crate to execute Agent Specs (.md).
- Ubiquitous: The system shall provide an Anvil Engine with a stateful tool-calling loop that complies with the Model Context Protocol (MCP).
- Ubiquitous: The system shall provide a unified Persona Runner Interface that abstracts the underlying LLM provider and execution environment.
- Optional: The system shall allow the Director to choose between `GEMINI` (external) and `ANVIL` (native) execution modes via project configuration.
- Ubiquitous: The system shall support multiple LLM providers (e.g., OpenAI, Anthropic, Gemini) via standardized SDKs or direct HTTP integrations.
- Ubiquitous: The system shall use the facility's existing `config.json` to resolve API keys and model parameters securely.
- Event-driven: When the Anvil Engine is verified against all core infrastructure tests, the system shall mark the external `gemini` dependency as DEPRECATED.
- State-driven: When the facility reaches the "Masterpiece" maturity level, the system shall provide a single, zero-dependency executable capable of autonomous reasoning and manufacturing.

### 2.2 Specialized Autonomous Agents
- Ubiquitous: The system shall implement a Facility Agent capable of reasoning about the entire project Registry to dynamically adjust the baton-passing state machine.
- Event-driven: When a task reaches the APPROVED status, the Integrator Agent shall autonomously merge the task worktree into `main`, resolve minor merge conflicts, and verify the global test suite.
- Ubiquitous: The system shall implement a Janitor routine to autonomously prune stale workspaces and rotate/centralize audit logs.
- Ubiquitous: The system shall implement an Overseer agent to monitor the Live Unified Stream and identify systemic failure patterns.
- Ubiquitous: The system shall implement a Toolsmith agent capable of writing, compiling, and registering new Rust-based MCP tools for The Furnace.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- **Cognitive Collapse:** GIVEN the Anvil Engine enters an infinite loop of repetitive tool calls THEN the system must detect the stagnation and terminate the pulse.
- **Provider Outage:** GIVEN the configured LLM provider becomes unavailable THEN the system must retry or fail gracefully with a descriptive error.
- **Context Window Overflow:** GIVEN a task with massive codebases exceeding the LLM's context window THEN the system must employ summarization or task-splitting strategies.
- **Persona Drift:** GIVEN a sub-agent begins to lose its specific instructions (e.g., Smith acting like a Planner) THEN the system must re-inject the Spec into the active context.
- **Rate Limit Exhaustion:** GIVEN parallel agents exhaust the LLM provider's API limits THEN the system must implement exponential backoff and request queuing.
- **Tool Call Hallucination:** GIVEN an agent attempts to call a tool that is not registered in The Furnace THEN the system must return a tool-not-found error to the agent.

### 3.2 Provable Properties (Invariants)
- **P-1 (Deterministic Reasoning):** For a fixed context and seed (where supported), the Anvil Engine shall produce consistent tool-calling sequences.
- **P-2 (Traceable Decisioning):** Every decision made by the Anvil Engine shall be recorded in the `audit.log` with the associated prompt and response.
- **P-3 (Resource Boundary):** The Anvil Engine shall never allow an agent to exceed its allocated execution time (timeout) or token limit.
- **P-4 (Spec Compliance):** The Anvil Engine shall strictly enforce the tool restrictions and persona constraints defined in the agent's Spec (.md).
- **P-5 (Zero Leakage):** No API keys or sensitive provider configuration shall ever be exposed in the agent's output or the `audit.log`.

## 4. SUCCESS CRITERIA
- The facility can successfully complete a TDD pulse using only the internal Anvil Engine and Governor dispatch.
- Zero reliance on external binary paths during agent execution.
- Successful execution of the "First Pour" (Forge building its own Anvil) using the Anvil engine.
- Successful implementation and verification of the Facility, Integrator, Janitor, Overseer, and Toolsmith agents.

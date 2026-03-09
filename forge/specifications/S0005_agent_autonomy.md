# S0005: AGENT AUTONOMY (THE ANVIL)
Status: IMPLEMENTATION
## 1. STATEMENT OF INTENT
This specification defines the evolution of the Forge from an external-agent dependent framework to a fully self-contained software manufacturing facility. It outlines the requirements for **The Anvil**, a native Rust-based execution engine that will eventually replace the need for the external `goose` binary.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 The Anvil Engine (Native Execution)
- Ubiquitous: The system shall implement a native Anvil Engine within the `forge-core` crate to execute Agent Recipes (.yaml).
- Ubiquitous: The system shall provide an Anvil Engine with a stateful tool-calling loop that complies with the Model Context Protocol (MCP).
- Ubiquitous: The system shall provide a unified Persona Runner Interface that abstracts the underlying LLM provider and execution environment.
- Optional: The system shall allow the Director to choose between `GOOSE` (external) and `ANVIL` (native) execution modes via project configuration.

### 2.2 LLM Provider Integration
- Ubiquitous: The system shall support multiple LLM providers (e.g., OpenAI, Anthropic, Gemini) via standardized SDKs or direct HTTP integrations.
- Ubiquitous: The system shall use the facility's existing `config.json` to resolve API keys and model parameters securely.

### 2.3 Phase 3 Transition (The Masterpiece)
- Event-driven: When the Anvil Engine is verified against all core infrastructure tests, the system shall mark the external `goose` dependency as DEPRECATED.
- State-driven: When the facility reaches the "Masterpiece" maturity level, the system shall provide a single, zero-dependency executable capable of autonomous reasoning and manufacturing.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- **Cognitive Collapse:** The Anvil Engine enters an infinite loop of repetitive tool calls or non-terminating reasoning steps.
- **Provider Outage:** The configured LLM provider (OpenAI, Gemini, etc.) becomes unavailable during a critical task pulse.
- **Context Window Overflow:** A task with massive codebases or complex EARS requirements exceeding the LLM's context window.
- **Persona Drift:** A sub-agent losing its specific instructions (e.g., Smith acting like a Planner) during a long-running execution.
- **Rate Limit Exhaustion:** Multiple parallel agents exhausting the LLM provider's API limits, leading to task stagnation (STUCK).
- **Tool Call Hallucination:** The agent attempting to call a tool that is not registered in The Furnace or provides invalid arguments.

### 3.2 Provable Properties (Invariants)
- **Deterministic Reasoning:** For a fixed context and seed (where supported), the Anvil Engine shall produce consistent tool-calling sequences.
- **Traceable Decisioning:** Every decision made by the Anvil Engine shall be recorded in the `audit.log` with the associated prompt and response.
- **Resource Boundary:** The Anvil Engine shall never allow an agent to exceed its allocated execution time (timeout) or token limit.
- **Recipe Compliance:** The Anvil Engine shall strictly enforce the tool restrictions defined in the agent's Recipe (.yaml).
- **Zero Leakage:** No API keys or sensitive provider configuration shall ever be exposed in the agent's output or the `audit.log`.

## 4. AUTONOMY ROADMAP: THE AGENT GAPS

To reach Level 4 Autonomy, the facility must evolve its specialized agent roster to close existing orchestration and maintenance gaps.

### 3.1 The Facility Agent (Cognitive Orchestration)
- **Role:** Replaces the hardcoded Rust Governor with a fully cognitive orchestrator.
- Ubiquitous: The system shall implement a Facility Agent capable of reasoning about the entire project Registry to dynamically adjust the baton-passing state machine, prioritize pulses, manage multi-task dependencies, and handle environmental failures (Ref: B0003-T14).

### 3.2 The Integrator Agent (Release Management)
- **Role:** Autonomous branch integration and merging.
- Event-driven: When a task reaches the APPROVED status, the system shall autonomously merge the task worktree into `main`, resolve minor merge conflicts, and verify the global test suite before pruning the workspace.

### 3.3 The Janitor Agent (Facility Hygiene)
- **Role:** Environmental maintenance and sanitization.
- Ubiquitous: The system shall implement a Janitor routine to autonomously prune stale workspaces, rotate and centralize audit logs, and ensure the workspace remains compliant with RE-6 (Zero Untracked Files) without stopping production.

### 3.4 The Overseer (Systemic Observability)
- **Role:** Proactive monitoring and pattern analysis.
- Ubiquitous: The system shall implement an Overseer agent to monitor the Live Unified Stream, identify systemic failure patterns, and alert the Director only when architectural intervention is required.

### 3.5 The Toolsmith (Self-Evolution)
- **Role:** Automated capability expansion.
- Ubiquitous: The system shall implement a Toolsmith agent capable of writing, compiling, and registering new Rust-based MCP tools for The Furnace when a Smith or Planner identifies a capability gap.

## 4. TECHNICAL CONSTRAINTS
- **Language:** Rust (Native implementation in `forge-core`).
- **Dependencies:** Minimize external dependencies; prefer standard LLM crates (e.g., `async-openai`, `rig`).
- **MCP Compatibility:** Must maintain 100% compatibility with The Furnace toolserver.

## 4. SUCCESS CRITERIA
- The facility can successfully complete a TDD pulse using only the internal Anvil Engine and Governor dispatch.
- Zero reliance on external binary paths during agent execution.
- Successful execution of the "First Pour" (Forge building its own Anvil) using the Anvil.

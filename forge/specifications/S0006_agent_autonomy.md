# S0006: AGENT AUTONOMY (THE ANVIL)
Status: DRAFT
## 1. STATEMENT OF INTENT
This specification defines the evolution of the Forge from an external-agent dependent framework to a fully self-contained software manufacturing facility. It outlines the requirements for **The Anvil**, a native Rust-based execution engine that will eventually replace the need for the external `goose` binary.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 The Anvil Engine (Native Execution)
- Ubiquitous: The system shall implement a native Anvil Engine within the `forge-core` crate to execute Agent Recipes (.yaml).
- **Ubiquitous:** The Anvil Engine shall provide a stateful tool-calling loop that complies with the Model Context Protocol (MCP).
- Ubiquitous: The system shall provide a unified Persona Runner Interface that abstracts the underlying LLM provider and execution environment.
- Optional: The system shall allow the Director to choose between `GOOSE` (external) and `ANVIL` (native) execution modes via project configuration.

### 2.2 LLM Provider Integration
- **Ubiquitous:** The Anvil Engine shall support multiple LLM providers (e.g., OpenAI, Anthropic, Gemini) via standardized SDKs or direct HTTP integrations.
- Ubiquitous: The system shall use the facility's existing `config.json` to resolve API keys and model parameters securely.

### 2.3 Phase 3 Transition (The Masterpiece)
- Ubiquitous: When the Anvil Engine is verified against all core infrastructure tests, the system shall mark the external `goose` dependency as DEPRECATED.
- **When the facility reaches the "Masterpiece" maturity level**, the `forge` binary shall be a single, zero-dependency executable capable of autonomous reasoning and manufacturing.

## 3. AUTONOMY ROADMAP: THE AGENT GAPS

To reach Level 4 Autonomy, the facility must evolve its specialized agent roster to close existing orchestration and maintenance gaps.

### 3.1 The Facility Agent (Cognitive Orchestration)
- **Role:** Replaces the hardcoded Rust Governor.
- **Requirement:** The system shall implement a Facility Agent capable of reasoning about the entire project Registry to prioritize pulses, manage multi-task dependencies, and handle environmental failures. (Ref: B0003-T14).

### 3.2 The Integrator Agent (Release Management)
- **Role:** Autonomous branch integration and merging.
- **Requirement:** When a task reaches the APPROVED status, the Integrator Agent shall autonomously merge the task worktree into `main`, resolve minor merge conflicts, and verify the global test suite before pruning the workspace.

### 3.3 The Janitor Agent (Facility Hygiene)
- **Role:** Environmental maintenance and sanitization.
- **Requirement:** The system shall implement a Janitor routine to autonomously prune stale workspaces, rotate and centralize audit logs, and ensure the workspace remains compliant with RE-6 (Zero Untracked Files) without stopping production.

### 3.4 The Overseer (Systemic Observability)
- **Role:** Proactive monitoring and pattern analysis.
- **Requirement:** The system shall implement an Overseer agent to monitor the Live Unified Stream, identify systemic failure patterns, and alert the Director only when architectural intervention is required.

### 3.5 The Toolsmith (Self-Evolution)
- **Role:** Automated capability expansion.
- **Requirement:** The Toolsmith agent shall be capable of writing, compiling, and registering new Rust-based MCP tools for The Furnace when a Smith or Planner identifies a capability gap.

## 4. TECHNICAL CONSTRAINTS
- **Language:** Rust (Native implementation in `forge-core`).
- **Dependencies:** Minimize external dependencies; prefer standard LLM crates (e.g., `async-openai`, `rig`).
- **MCP Compatibility:** Must maintain 100% compatibility with The Furnace toolserver.

## 4. SUCCESS CRITERIA
- The `subagent` tool can successfully complete a TDD pulse using only the internal Anvil Engine.
- Zero reliance on external binary paths during agent execution.
- Successful execution of the "First Pour" (Forge building its own Anvil) using the Anvil.

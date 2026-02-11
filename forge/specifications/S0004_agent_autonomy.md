# S0004: AGENT AUTONOMY (THE ANVIL)
Status: DRAFT
## 1. STATEMENT OF INTENT
This specification defines the evolution of the Forge from an external-agent dependent framework to a fully self-contained software manufacturing facility. It outlines the requirements for **The Anvil**, a native Rust-based execution engine that will eventually replace the need for the external `goose` binary.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 The Anvil Engine (Native Execution)
- **Ubiquitous:** The system shall implement a native **Anvil Engine** within the `forge-core` crate to execute Agent Recipes (.yaml).
- **Ubiquitous:** The Anvil Engine shall provide a stateful tool-calling loop that complies with the Model Context Protocol (MCP).
- **Ubiquitous:** The system shall provide a unified **Persona Runner Interface** that abstracts the underlying LLM provider and execution environment.
- **Optional:** The system shall allow the Director to choose between `GOOSE` (external) and `ANVIL` (native) execution modes via project configuration.

### 2.2 LLM Provider Integration
- **Ubiquitous:** The Anvil Engine shall support multiple LLM providers (e.g., OpenAI, Anthropic, Gemini) via standardized SDKs or direct HTTP integrations.
- **Ubiquitous:** The system shall use the facility's existing `config.json` to resolve API keys and model parameters securely.

### 2.3 Phase 3 Transition (The Masterpiece)
- **When the Anvil Engine is verified against all core infrastructure tests**, the system shall mark the external `goose` dependency as **DEPRECATED**.
- **When the facility reaches the "Masterpiece" maturity level**, the `forge` binary shall be a single, zero-dependency executable capable of autonomous reasoning and manufacturing.

## 3. TECHNICAL CONSTRAINTS
- **Language:** Rust (Native implementation in `forge-core`).
- **Dependencies:** Minimize external dependencies; prefer standard LLM crates (e.g., `async-openai`, `rig`).
- **MCP Compatibility:** Must maintain 100% compatibility with The Furnace toolserver.

## 4. SUCCESS CRITERIA
- The `subagent` tool can successfully complete a TDD pulse using only the internal Anvil Engine.
- Zero reliance on external binary paths during agent execution.
- Successful execution of the "First Pour" (Forge building its own Anvil) using the Anvil.

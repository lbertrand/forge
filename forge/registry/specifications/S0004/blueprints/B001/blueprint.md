# B001: AGENT ORCHESTRATION (THE ANVIL)

## 1. OBJECTIVE
- INTENT: Transition the facility from external CLI dependencies to a native, self-contained manufacturing engine.
- GOAL: Achieve zero-dependency HITL-gated reasoning using direct LLM provider API integration.

## 2. TECHNICAL DESIGN

### 2.1 Architecture Overview
- **THE ANVIL ENGINE:** A native Rust execution loop in `forge-core` that manages multi-turn reasoning and tool orchestration.
- **PROVIDER ABSTRACTION:** Direct implementation of REST API clients for Gemini, OpenAI, and Anthropic to ensure precise control over context and token usage.
- **COGNITIVE LAUNCHERS:** Refactoring of all facility subcommands (`vision`, `plan`, `work`, `sync`, `merge`) into thin wrappers that ignite cognitive agents.
- **MCP ORCHESTRATION:** A stateful tool-routing layer that maps agent requests to registered Furnace MCP tools.

### 2.2 Interface Contracts (RE-29)
- `AnvilEngine::run(persona, tools, context) -> Result<PulseSummary>`: provider-agnostic entry point.
- `LlmProvider::complete(messages, tools) -> Result<LlmResponse>`: one method per provider.

### 2.3 I/O Boundary & Trait Abstractions (RE-51, RE-52)
- LLM provider HTTP calls: Trait: `LlmProvider` | Real impl: `providers/` | Test double: `MockLlmProvider`
- Agent process spawning: Trait: `AgentExecutor` | Real impl: `executor.rs` | Test double: `MockAgentExecutor`

### 2.4 Provable Properties (Invariants)
- P-1 (Tool Containment): The Anvil Engine SHALL NOT allow an agent to call any tool not explicitly listed in its persona specification.
- P-2 (Decision Traceability): Every internal reasoning turn and resulting tool call MUST be recorded in the facility audit trail.
- P-3 (Secrets Isolation): Provider API keys SHALL be resolved at runtime from `config.json` and never persisted in agent histories or logs.

### 2.5 Hyrum's Law Awareness
- The multi-turn loop turn count is observable — do not hardcode assumptions about turn limits in callers.

### 2.6 External Dependencies (RE-35)
- `reqwest`: existing approved dependency for HTTP provider calls.
- `rig` or `async-openai`: new dependency — requires Director approval per RE-32. Inclusion in this Blueprint satisfies the mandate.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- **Cognitive Stagnation:** GIVEN an agent that enters a repetitive tool-calling loop, WHEN the maximum turn limit is exceeded, THEN the Anvil Engine SHALL terminate the pulse.
- **Tool Hallucination:** GIVEN an agent that attempts to call a non-existent tool, WHEN the request reaches the routing layer, THEN the system SHALL return a standard `tool_not_found` error.
- **Context Exhaustion:** GIVEN a task context that nears the LLM provider's window limit, WHEN the next turn is processed, THEN the engine SHALL apply an automated summarization strategy.

## 4. SUCCESS CRITERIA
- Native Manufacturing: The facility successfully completes a full TDD implementation pulse using only the native Anvil engine.
- Dependency Purge: 100% elimination of requirements for external binary paths during standard agent operations.
- Operational Reliability: 100% recovery from API rate limits via automated jitter and exponential backoff.

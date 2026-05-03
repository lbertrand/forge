# B001: AGENT ORCHESTRATION (THE ANVIL)

## 1. OBJECTIVE
Transition the facility from external CLI dependencies to the "Anvil Engine," a native Rust-based execution loop that implements a stateful, tool-calling reasoning loop with built-in safety termination.

## 2. TECHNICAL DESIGN

### 2.1 The Anvil Core (Phased Slices)
The engine is implemented as a sequence of decoupled modules:
1. **Provider Layer:** `trait ProviderClient` abstracts OpenAI, Anthropic, and Google. Handles rate-limiting and framing.
2. **Protocol Layer:** `McpDispatcher` bridges the Anvil Engine with the Furnace. Enforces tool schema validation.
3. **Reasoning Layer:** `TurnLoop` manages the multi-turn interaction. Implements "Cognitive Stagnation" detection to break infinite loops.
4. **Context Layer:** `PersonaManager` injects specifications and manages sliding-window context truncation.

### 2.2 Interface Contracts (RE-29)
- `ProviderClient::complete(messages, tools) -> Result<Response>`
- `TurnLoop::run(request: AnvilRequest) -> Result<PulseSummary>`

### 2.3 Provable Properties (Invariants)
- P-1 (Traceability): Every reasoning turn and tool call outcome MUST be logged in the facility audit trail.
- P-2 (Stagnation Kill): Any pulse that repeats a tool/parameter pair 3 times consecutively MUST be terminated.
- P-3 (Secrets Safety): Provider API keys SHALL remain isolated in `config.json` and never enter the prompt context.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- **Stagnation Loop:** GIVEN an agent stuck in a `list_directory` loop, WHEN the 3rd identical call is detected, THEN the `TurnLoop` SHALL terminate with a `StagnationError`.
- **Tool Hallucination:** GIVEN an agent attempting to call an unregistered tool, THEN the `McpDispatcher` SHALL return a standard error before calling the provider.
- **Provider Rate Limit:** GIVEN a 429 response, THEN the `ProviderClient` SHALL apply exponential backoff.

## 4. SUCCESS CRITERIA
- Native Autonomy: Successful TDD completion using only the native Anvil engine.
- Dependency Purge: 100% removal of external CLI requirements for agent pulses.

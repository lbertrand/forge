# B003: Anvil Tool-Calling Loop

## 1. OBJECTIVE
- INTENT: Satisfy S0004 Section 3.1 (Anvil Core) and 3.4 (MCP & Persona Integration) by extending the B002 client into a working tool-calling loop that dispatches into the existing Furnace MCP server.
- GOAL: A multi-turn reasoning loop that can call Furnace tools, feed results back to the model, and terminate correctly — with zero local tool-execution logic.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
The Anvil composes the selected library's own tool-calling/MCP-client support with the Furnace MCP server over its existing SSE/stdio transport, exactly as `agy`/`gemini` do today. This blueprint does not touch protocol enforcement (role/scope gates, stagnation, audit) — that's B004. The goal here is purely mechanical: prove the turn loop and tool dispatch work correctly end-to-end against Furnace.

> Sequencing note: per RE-9 (Local-Only Dependencies), Registry `depends_on` is scoped to tasks within the same blueprint — this blueprint's tasks carry no formal Registry dependency on B002. Do not begin this blueprint's tasks before B002 is complete: T01 requires `AnvilClient` (B002-T02) to exist.

### 2.2 Interface Contracts (RE-29)
- `ToolDispatcher` (trait): `async fn dispatch(&self, tool_name: &str, arguments: serde_json::Value) -> Result<serde_json::Value>` — abstracts the MCP call to Furnace.
- `FurnaceToolDispatcher` (struct): real implementation composing the selected library's MCP client against the running Furnace server.
- `AnvilEngine` (struct): owns conversation state, drives the turn loop, calls `AnvilClient` (from B002) and `ToolDispatcher`.

### 2.3 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- Tool Execution: Trait: `ToolDispatcher` | Real impl: `FurnaceToolDispatcher` | Test double: `MockToolDispatcher`

### 2.4 Integration, Mounting & Routing Architecture (RE-81, RE-82)
- Tool Dispatcher Mounting: Mount point: MCP Client Bridge (`crates/forge-core/src/anvil/dispatcher.rs`) | Route/Command: `dispatch()` invocation | Event/Trigger: Tool call JSON-RPC request to Furnace
- Turn Loop Mounting: Mount point: Anvil Engine (`crates/forge-core/src/anvil/engine.rs`) | Route/Command: `AnvilEngine::run()` | Event/Trigger: Persona pulse reasoning loop

### 2.5 Hyrum's Law Awareness
- Furnace's tool list (`list_tools`) is read at Anvil startup; if Furnace's tool schema changes shape at runtime (e.g. mid-session facility update), a stale cached schema in the Anvil could silently mismatch actual tool behavior.

### 2.6 External Dependencies (RE-35)
- No new external dependencies beyond B002's confirmed library — reuses its MCP-client capability.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- Furnace Unreachable: GIVEN the Furnace MCP server is not running, WHEN the Anvil attempts to dispatch a tool call, THEN it SHALL fail gracefully with a retryable error rather than executing anything locally.
- Malformed Tool Call: GIVEN the LLM returns a tool-call request with arguments that don't match the tool's schema, WHEN the Anvil validates it, THEN it SHALL surface a clear error back to the model as the tool result, allowing it to retry, rather than crashing the loop.
- Clean Termination: GIVEN the LLM returns a final answer with no further tool calls, WHEN the turn loop checks for continuation, THEN it SHALL terminate cleanly and return the final state.

### 3.2 Provable Properties (Invariants)
- P-1 (Single Tool Authority): Every tool call in this blueprint's tests SHALL be traced to an actual Furnace MCP request — no tool is ever executed by Anvil-local code.
- P-2 (State Consistency): Conversation state after N turns SHALL always be reconstructible as an ordered list of (message, tool-call, tool-result) tuples for audit purposes.

## 4. SUCCESS CRITERIA
- A single Furnace tool (e.g. `read_pulse`) can be called successfully through the full Anvil turn loop, against a real running Furnace instance, in an integration test.
- Multi-turn conversations (at least 3 sequential tool calls) complete correctly and terminate.

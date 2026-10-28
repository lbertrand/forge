# B001: Modern Stream Processor Formatting & Furnace MCP Identity Alignment

## 1. OBJECTIVE
- INTENT: Satisfies S0024 by introducing a pure `FacilityIdentity` domain abstraction in `crates/forge-core/src/pure/identity.rs`, enforcing a strict 1/2/3 parameter contract across all Furnace MCP tools, purging `global_id` from agent persona prompts, and upgrading `stream_processor.rs` with Option C workspace-relative paths, line bounds, and rich MCP telemetry.
- GOAL: Achieve 100% parameter predictability across Furnace tools, eliminate agent parameter confusion, and provide clear file-level and MCP-level terminal visibility during worker execution.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
The system refactors three architectural boundaries:
1. **Pure Identity Core (`crates/forge-core/src/pure/identity.rs`)**:
   - `FacilityIdentity`: Pure struct containing `specification_id: String`, `blueprint_id: Option<String>`, `task_id: Option<String>`.
   - Parsing: `FacilityIdentity::from_json(&serde_json::Value)` extracts fields and explicitly returns `Err(IdentityError::DeprecatedGlobalId)` if `global_id` is supplied.
   - Validation: `validate_specification()`, `validate_blueprint()`, and `validate_task()` enforce the exact 1, 2, or 3 identifier levels.
   - String Formatting: `to_canonical_id()` / `Display` formats `Sxxxx-Byyy-Tzz`, `Sxxxx-Byyy`, or `Sxxxx` for logs and telemetry.
   - Path Derivation: `to_registry_path()` and `to_workspace_path(project_root)` derive relative and root-scoped paths without hardcoding formatting strings across caller crates.
2. **MCP Parameter Boundary (`crates/furnace-mcp`)**:
   - `crates/furnace-mcp/src/tools/system_list.rs` & `registry.rs`: Removes all `global_id` fields from tool schemas. Tools accept either the explicit 1, 2, or 3 parameters, or infer task identity from authenticated worker scope.
   - Handlers utilize `FacilityIdentity` to validate incoming requests. Any payload containing `global_id` is rejected.
3. **Agent Prompt Generation (`crates/forge-cli`)**:
   - `crates/forge-cli/src/commands/work/worker/executor/types.rs`: Purges `global_id` from `# FORGE OPERATIONAL CONTEXT` and instructs agents exclusively on the 1, 2, or 3 parameter conventions.
4. **Stream Telemetry Boundary (`crates/forge-cli`)**:
   - `crates/forge-cli/src/commands/work/worker/stream_processor.rs`: Introduces `format_workspace_path` (Option C) which detects and strips `_runtime/workspaces/<gid>/` prefixes.
   - Handles modern native tools: `read_file` (with line ranges `(L{start}-{end})` / `(L{start}+)` and step output detection `output.txt` -> `🔍 Read Output: step <N>`), `write_file` (with append support), and `edit_file`.
   - Formats Furnace MCP tools with composed canonical IDs (`Sxxxx-Byyy-Tzz`, `Sxxxx-Byyy`, `Sxxxx`).
   - Attributes failing tool names in tool failure events: `⚠ Tool Failed (<tool_name>): <err_detail>`.
   - Keeps source files under 500 lines by maintaining tests in a sibling test submodule (`crates/forge-cli/src/commands/work/worker/stream_processor/tests.rs` or `#[cfg(test)]`).

### 2.2 Interface Contracts (RE-29)
- **`FacilityIdentity` Pure Struct**:
  - `pub specification_id: String`
  - `pub blueprint_id: Option<String>`
  - `pub task_id: Option<String>`
  - Methods: `from_json(&Value) -> Result<Self>`, `validate_task(&self) -> Result<(&str, &str, &str)>`, `validate_blueprint(&self) -> Result<(&str, &str)>`, `validate_specification(&self) -> Result<&str>`, `to_canonical_id(&self) -> String`, `to_registry_path(&self) -> PathBuf`.
- **Furnace Task Tool Contract**:
  - Arguments: `specification_id: String`, `blueprint_id: String`, `task_id: String` (all three required if outside worker pulse scope).
  - Rejection: Returns error if `global_id` is passed.
- **Path Normalization Contract**:
  - `format_workspace_path(path_str: &str) -> String`: If `path_str` contains `_runtime/workspaces/<gid>/`, returns the substring after that prefix. If path is `.system_generated/steps/<step>/output.txt`, returns `output.txt (step <step>)`. Otherwise, returns the relative or normalized path unchanged.

### 2.3 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- MCP JSON-RPC Dispatcher: Trait: `McpToolHandler` | Real impl: `crates/furnace-mcp/src/tools/` | Test double: `system_tests.rs` / `registry_tests.rs` in-memory JSON calls
- Stream Output Writer: Trait: `StreamSink` / standard stdout | Real impl: `stream_processor::print_line` | Test double: `StreamContext` memory buffers

### 2.4 Integration, Mounting & Routing Architecture (RE-81, RE-82, RE-83, RE-84)
- Pure Identity Integration:
  - Parent Mount File: `crates/forge-core/src/pure/mod.rs`
  - Mount Point / Shell: Pure Core module tree
  - Call-Chain Trace: Domain Call -> `forge_core::pure::identity::FacilityIdentity`
- Stream Processor Integration:
  - Parent Mount File: `crates/forge-cli/src/commands/work/worker/spawner.rs`
  - Mount Point / Shell: `spawn_agent` worker line-processing loop
  - Route / Command: `forge work` agent stdout stream
  - Call-Chain Trace: `forge work` -> `worker::spawner::spawn_agent` -> `stream_processor::process_stream_line` -> `handle_step_update` -> `format_tool_call` -> `print_line` -> stdout
  - Event / Trigger: Agent process outputs NDJSON stream line (`{"event":"step_update", ...}`)
  - Visual Mock Reference: Section 2.3 of Specification S0024
- MCP Router Integration:
  - Parent Mount File: `crates/furnace-mcp/src/server.rs`
  - Mount Point / Shell: Axum Router (`POST /mcp`, `GET /mcp`) & `rpc.rs`
  - Route / Command: `/mcp` JSON-RPC endpoint
  - Call-Chain Trace: Agent HTTP client -> `/mcp` handler -> `process_jsonrpc` -> `call_tool` -> `spec_task_tools` / `system`
  - Event / Trigger: Incoming JSON-RPC tool invocation

### 2.5 Hyrum's Law Awareness
- In-flight Agent Output Buffering: The stream processor relies on newline-delimited JSON events. Plain text or unstructured stderr lines continue to route through `process_log_line` without breaking JSON stream decoding.
- Internal Filesystem Isolation: Internal pulse paths (`_runtime/tasks/<global_id>/pulse.json`) and git branch naming conventions (`task/<global_id>`) remain internal to Furnace and Forge CLI; agents never construct or see these paths directly.

### 2.6 External Dependencies (RE-35)
- Standard Library & Existing Crates: Standard Rust standard library, `serde`, `serde_json`. Zero new external dependencies required.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- Option C Long Workspace Paths: GIVEN an absolute path `/Users/.../forge/_runtime/workspaces/S0024-B001-T01/crates/forge-cli/src/lib.rs` WHEN processed by `format_path` THEN the workspace prefix is stripped, yielding `crates/forge-cli/src/lib.rs`.
- Non-Workspace Paths: GIVEN a relative path `forge/registry/vision.md` WHEN processed THEN it is displayed unchanged as `forge/registry/vision.md`.
- Line Number Combinations: GIVEN `read_file` with both `StartLine` and `EndLine` WHEN formatted THEN output includes `(L<start>-<end>)`; GIVEN only `StartLine` THEN output includes `(L<start>+)`.
- Step Output Inspection: GIVEN a tool reading `.system_generated/steps/14/output.txt` WHEN formatted THEN output displays `🔍 Read Output: step 14`.
- Rejection of Global ID: GIVEN an agent invoking `read_task_definition` with `{"global_id": "S0001-B001-T01"}` WHEN validated by Furnace THEN the tool returns an error requiring `specification_id`, `blueprint_id`, and `task_id`.
- Scoped Fallback in Live Pulse: GIVEN a worker executing within pulse scope `S0024-B001-T02` invoking `read_pulse` with `{}` WHEN processed THEN Furnace infers the task identity from scope.
- FacilityIdentity Hierarchy Validation: GIVEN a `FacilityIdentity` with only `specification_id` WHEN `validate_task()` is called THEN an error is returned indicating missing `blueprint_id` and `task_id`.
- Tool Failure Attribution: GIVEN a failed tool call for `manage_task` with error message `task not found` WHEN processed THEN output formats as `⚠ Tool Failed (manage_task): task not found`.

### 3.2 Provable Properties (Invariants)
- P-1 (Zero Global ID in Schemas): Zero tools in Furnace MCP declare a `global_id` property in their inputSchema.
- P-2 (Parameter Strictness): Specification tools accept 1 ID, Blueprint tools accept 2 IDs, Task tools accept 3 IDs.
- P-3 (Path Cleanliness): File paths displayed in terminal output do not contain `_runtime/workspaces/<gid>/` prefix strings.

## 4. SUCCESS CRITERIA
- All Furnace MCP tool schemas require exact 1, 2, or 3 parameters and zero schemas contain `global_id`.
- Passing `global_id` to Furnace MCP tools returns a clear error requiring explicit hierarchical IDs.
- Persona prompts built by `forge-cli` contain no `global_id` field in operational context or tool instructions.
- Stream processor formats `read_file`, `write_file`, and `edit_file` with clean workspace-relative paths and line numbers.
- Stream processor attributes failing tool names in tool failure error lines.
- Full workspace test suite passes with zero regressions.

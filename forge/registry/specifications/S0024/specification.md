# S0024: Furnace MCP Parameter Uniformity & Stream Logging Observability

## 1. STATEMENT OF INTENT
- INTENT: Standardize all Furnace MCP tool schemas and implementations on exact 1, 2, or 3 hierarchical parameters (`specification_id`, `blueprint_id`, `task_id`) via a pure `FacilityIdentity` domain abstraction, completely removing `global_id` from MCP tool inputs and agent persona prompt contexts, while upgrading the CLI stream processor to format modern Antigravity native file tools (`read_file`, `write_file`, `edit_file`) with full workspace-relative paths (Option C) and enriched MCP telemetry.
- SCOPE: Covers `crates/forge-core/src/pure/identity.rs`, `crates/furnace-mcp` tool schemas and handlers (`registry.rs`, `system.rs`, `system_list.rs`, `verification.rs`), `crates/forge-cli` worker prompt construction (`types.rs`), and `crates/forge-cli` stream processor (`stream_processor.rs`).
- GOAL: Eliminate agent schema confusion by enforcing a strict 1/2/3 parameter contract across all Furnace tools, purge `global_id` from agent operational prompts, and provide clear file-level and MCP-level visibility during agent runs.
- CLOSED LOOP (RE-79): Agent executes native file or Furnace MCP tool -> Furnace validates 1/2/3 parameters via `FacilityIdentity` without global_id parsing errors -> Stream processor intercepts NDJSON stream event -> Formats full workspace-relative path and canonical ID -> Developer observes real-time high-signal terminal feedback.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Core Capabilities
- Ubiquitous: The Furnace MCP server SHALL require exactly one identifier parameter (`specification_id`) for specification tools (`read_specification`, `write_specification`).
- Ubiquitous: The Furnace MCP server SHALL require exactly two identifier parameters (`specification_id`, `blueprint_id`) for blueprint tools (`read_blueprint`, `write_blueprint`).
- Ubiquitous: The Furnace MCP server SHALL require exactly three identifier parameters (`specification_id`, `blueprint_id`, `task_id`) for task tools (`read_task_definition`, `write_task_definition`, `transition_task`, `industrial_merge`, `read_pulse`, `patch_pulse`, `transition_pulse_phase`, `read_crisis`, `patch_crisis`, `read_findings`, `append_finding`, `read_audit_log`, `append_audit`), optionally defaulting to the active task pulse scope when executed within an authenticated worker session.
- Unwanted: IF an agent passes a `global_id` parameter to any Furnace MCP tool, the system SHALL reject the invocation with an informative error stating that `global_id` has been removed in favor of `specification_id`, `blueprint_id`, and `task_id`.
- Ubiquitous: The Pure Core in `crates/forge-core/src/pure/identity.rs` SHALL provide a side-effect-free `FacilityIdentity` struct supporting validation for 1, 2, or 3 identifiers, conversion to canonical display strings (`Sxxxx-Byyy-Tzz`, `Sxxxx-Byyy`, `Sxxxx`), and conversion to relative filesystem paths.
- Ubiquitous: The orchestrator prompt builder in `crates/forge-cli/src/commands/work/worker/executor/types.rs` SHALL NOT include `global_id` in the persona's `# FORGE OPERATIONAL CONTEXT` or tool usage instructions.
- Event-driven: WHEN the stream processor encounters a `read_file` or `view_file` tool event, the system SHALL format the output as `🔍 Read: <path>` (or `🔍 Read: <path> (L<start>-<end>)` when line numbers are present).
- Event-driven: WHEN the stream processor encounters a `write_file` or `write_to_file` tool event, the system SHALL format the output as `✎ Write: <path>` (or `✎ Append: <path>` when append is true).
- Event-driven: WHEN the stream processor encounters an `edit_file` or `replace_file_content` tool event, the system SHALL format the output as `✎ Edit: <path>`.
- State-driven: WHILE formatting file tool paths, the stream processor SHALL strip the ephemeral workspace prefix (`_runtime/workspaces/<gid>/`) to display the full workspace-relative path.
- Event-driven: WHEN a file tool event targets command step output (`output.txt` within a `.system_generated/steps/<step>/` directory), the stream processor SHALL format the output as `🔍 Read Output: step <step>`.
- Event-driven: WHEN a tool execution event reports an error state, the stream processor SHALL attribute the failing tool name in the format `⚠ Tool Failed (<tool_name>): <err_detail>`.
- Event-driven: WHEN the stream processor encounters a Furnace MCP tool event, the system SHALL format the action with the composed canonical identifier (`Sxxxx-Byyy-Tzz`, `Sxxxx-Byyy`, or `Sxxxx`).

### 2.2 Operational Lifecycle (RE-80)
- Event-driven: WHEN launching the Furnace MCP server or an agent session, the system SHALL register schemas enforcing exact 1, 2, or 3 identifier parameters.
- Ubiquitous: The system SHALL provide persistent access via `forge status` and execution logs to inspect stream telemetry and tool invocation status.
- State-driven: WHILE agents execute tasks, the system SHALL display active tool progress indicators (`$`, `🔍`, `✎`, `⚡`, `📖`, `🛡`).
- Unwanted: IF an agent attempts to pass legacy or malformed parameters, the system SHALL return actionable error diagnostics in the tool response.

### 2.3 Observable Presentation & Four-State Surface (RE-79, RE-81)
- Ubiquitous: The stream processor SHALL present formatted tool events on standard output at `crates/forge-cli/src/commands/work/worker/stream_processor.rs`.
- State-driven: WHILE an agent session is initializing with no tool calls, the system SHALL display the session initialization header.
- State-driven: WHILE tools are actively executing, the system SHALL display active tool progress indicators (`$`, `🔍`, `✎`, `⚡`, `📖`, `🛡`).
- Event-driven: WHEN tool execution completes, the system SHALL display populated tool results and state transitions.
- Unwanted: IF tool execution encounters an error, the system SHALL render `⚠ Tool Failed (<tool_name>): <err_detail>` with actionable failure details.
- Ubiquitous: The system SHALL render the interactive terminal layout adhering to the following wireframe reference:

```text
+---------------------------------------------------------------------------------------+
| [18:38:20] [SMITH] [S0024-B001-T01] 📖 Read Task: S0024-B001-T01                     |
| [18:38:22] [SMITH] [S0024-B001-T01] 🔍 Read: crates/forge-cli/src/worker.rs (L25-60)  |
| [18:38:25] [SMITH] [S0024-B001-T01] ✎ Edit: crates/forge-cli/src/worker.rs            |
| [18:38:28] [SMITH] [S0024-B001-T01] $ cargo test -p forge-cli                         |
| [18:38:32] [SMITH] [S0024-B001-T01] 🛡 Verify Modularity: crates/forge-cli/...        |
| [18:38:35] [SMITH] [S0024-B001-T01] ⚡ Phase Transition: IMPLEMENTATION -> INSPECTION |
+---------------------------------------------------------------------------------------+
```

### 2.4 End-to-End User Verification Walkthrough (RE-79, RE-80)
1. Step 1 (Cold Launch): User runs `forge work` on a task in a workspace.
2. Step 2 (Navigation): Worker spawner launches `agy` with persona prompt containing 1/2/3 parameter instructions and no `global_id`.
3. Step 3 (Initial Observation): Agent calls `read_task_definition` with `specification_id`, `blueprint_id`, `task_id`; stream processor prints `📖 Read Task: S0024-B001-T01`.
4. Step 4 (Execution): Agent calls `read_file` and `edit_file` on workspace files; stream processor prints `🔍 Read: crates/... (L1-50)` and `✎ Edit: crates/...`.
5. Step 5 (Final Observation): User observes complete, clean, workspace-relative paths and canonical IDs in real-time terminal output.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Option C Long Workspace Paths: GIVEN an absolute path `/Users/.../forge/_runtime/workspaces/S0024-B001-T01/crates/forge-cli/src/lib.rs` WHEN processed by `format_path` THEN the workspace prefix is stripped, yielding `crates/forge-cli/src/lib.rs`.
- Non-Workspace Paths: GIVEN a relative path `forge/registry/vision.md` WHEN processed THEN it is displayed unchanged as `forge/registry/vision.md`.
- Line Number Combinations: GIVEN `read_file` with both `StartLine` and `EndLine` WHEN formatted THEN output includes `(L<start>-<end>)`; GIVEN only `StartLine` THEN output includes `(L<start>+)`.
- Step Output Inspection: GIVEN a tool reading `.system_generated/steps/14/output.txt` WHEN formatted THEN output displays `🔍 Read Output: step 14`.
- Rejection of Global ID: GIVEN an agent invoking `read_task_definition` with `{"global_id": "S0001-B001-T01"}` WHEN validated by Furnace THEN the tool returns an error requiring `specification_id`, `blueprint_id`, and `task_id`.
- Scoped Fallback in Live Pulse: GIVEN a worker executing within pulse scope `S0024-B001-T01` invoking `read_pulse` with `{}` WHEN processed THEN Furnace infers the task identity from scope.
- FacilityIdentity Hierarchy Validation: GIVEN a `FacilityIdentity` with only `specification_id` WHEN `validate_task()` is called THEN an error is returned indicating missing `blueprint_id` and `task_id`.

### 3.2 Provable Properties (Invariants)
- P-1 (Zero Global ID in Schemas): Zero tools in Furnace MCP declare a `global_id` property in their inputSchema.
- P-2 (Parameter Strictness): Specification tools accept 1 ID, Blueprint tools accept 2 IDs, Task tools accept 3 IDs.
- P-3 (Path Cleanliness): File paths displayed in terminal output do not contain `_runtime/workspaces/<gid>/` prefix strings.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Renaming internal git branches or filesystem archive directories (internal storage still uses `Sxxxx-Byyy-Tzz`).
- Non-Goal: Altering the NDJSON event stream protocol emitted by `agy`.

### 4.2 Technical Constraints (RE-35)
- Standard Library & Existing Crates: All formatting and parameter validation logic implemented in standard Rust using existing dependencies (`serde`, `serde_json`, `std::path`).

### 4.3 Architectural Rationale
- Selected Approach: Hard cut of `global_id` from MCP inputs in favor of 1/2/3 parameters, coupled with Option C workspace-relative path formatting.
- Alternatives Considered: Retaining `global_id` as primary — Discarded due to ongoing agent confusion and parameter divergence between registry tools and system tools.
- Expected Consequences: Requires updating unit tests in `furnace-mcp` that invoke tools with `global_id`.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- All Furnace MCP tool schemas require exact 1, 2, or 3 parameters and zero schemas contain `global_id`.
- Passing `global_id` to Furnace MCP tools returns a clear error requiring explicit hierarchical IDs.
- Persona prompts built by `forge-cli` contain no `global_id` field in operational context or tool instructions.
- Stream processor formats `read_file`, `write_file`, and `edit_file` with clean workspace-relative paths and line numbers.
- Stream processor attributes failing tool names in tool failure error lines.
- Full workspace test suite passes with zero regressions.

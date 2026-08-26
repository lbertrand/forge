# B004: Anvil Protocol Enforcement & Safety

## 1. OBJECTIVE
- INTENT: Satisfy S0004 Section 3.2 (Protocol Enforcement), 3.3 (Unified Audit & Stagnation Detection), and 3.6 (Credential Handling) by wrapping the B003 turn loop with the mandatory safety and compliance layer.
- GOAL: The native engine enforces role/scope gating, detects and halts cognitive stagnation, streams every turn into the existing audit log format, and never leaks credentials — all as independently testable, thin layers around the B003 loop.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
Each concern in this blueprint is a distinct middleware layer wrapping `AnvilEngine::run` (from B003), not a single monolithic "protocol wrapper." This directly avoids repeating the mistake of the original plan's single "enforce RE-01 to RE-68" task. Role/scope gating reuses Furnace's own existing gate logic (it already gates every caller, including the current `agy`/`gemini` path) rather than reimplementing it for the native engine specifically.

> Sequencing note: per RE-9 (Local-Only Dependencies), Registry `depends_on` is scoped to tasks within the same blueprint — this blueprint's tasks carry no formal Registry dependency on B003. Do not begin this blueprint's tasks before B003 is complete: all four tasks here wrap `AnvilEngine`/`ToolDispatcher` (B003-T03), and T04 additionally requires `RigAnvilClient` (B002-T02).

### 2.2 Interface Contracts (RE-29)
- `ProtocolWrapper` (struct): composes stagnation detection + audit recording around a `ToolDispatcher`, implementing `ToolDispatcher` itself (decorator pattern) so `AnvilEngine` is unaware of the wrapping.
- `StagnationDetector`: `fn record_call(&mut self, tool_name: &str, arguments: &serde_json::Value) -> Result<(), StagnationError>`.
- `AuditRecorder`: `fn record_turn(&self, turn: &TurnRecord) -> Result<()>` — writes into the existing `pure::audit` format.

### 2.3 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- Stagnation Tracking: Pure logic (in-memory call-signature history); no I/O boundary.
- Audit Persistence: Trait: reuses existing `AuditLog::record` (crate::registry / pure::audit); Test double: existing in-memory test harness already used elsewhere in the codebase.

### 2.4 Integration, Mounting & Routing Architecture (RE-81, RE-82)
- Protocol Wrapper Mounting: Mount point: Anvil Engine Pipeline (`crates/forge-core/src/anvil/protocol.rs`) | Route/Command: Tool call decorator pipeline | Event/Trigger: Tool dispatch inspection & stagnation check
- Audit Stream Mounting: Mount point: Audit Log Collector (`crates/forge-core/src/pure/audit.rs`) | Route/Command: `AuditRecorder::record_turn()` | Event/Trigger: Turn completion event

### 2.5 Hyrum's Law Awareness
- Role/scope gating today implicitly assumes the caller is a separate OS process (agy/gemini) reaching Furnace over the wire; a long-lived in-process native engine changes the process-boundary assumptions Furnace's gate logic may have been informally relying on (e.g. one-role-per-process). This SHALL be explicitly verified, not assumed, in T01.

### 2.6 External Dependencies (RE-35)
- None. This blueprint is pure composition over existing Forge infrastructure (Furnace's gate logic, `pure::audit`).

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- Unauthorized Tool Call: GIVEN a native-engine pulse running as Inspector, WHEN the model attempts to call a Smith-only tool (e.g. `write_task_definition`), THEN Furnace's existing role gate SHALL reject it exactly as it would for the external-CLI path today.
- Stagnation Loop: GIVEN the model calls the same tool with identical arguments repeatedly, WHEN the repeat count exceeds the configured threshold, THEN the pulse SHALL terminate with `StagnationError` and record a finding.
- Credential in Error Path: GIVEN a provider error occurs mid-pulse, WHEN the error is logged to the audit trail, THEN the raw API key SHALL NOT appear anywhere in the persisted record.

### 3.2 Provable Properties (Invariants)
- P-1 (Traceability): 100% of tool calls made through `ProtocolWrapper` SHALL produce a corresponding audit entry.
- P-2 (Gate Parity): Every role/scope rejection produced by the native engine path SHALL be identical in outcome to the equivalent rejection on the existing `agy`/`gemini` path, for the same role and tool.
- P-3 (Credential Immunity): No audit entry, finding, or error SHALL ever contain a raw API credential (extends B002's P-2 to the full wrapped loop).

## 4. SUCCESS CRITERIA
- A simulated unauthorized tool call is rejected identically whether routed through the native engine or the existing executor.
- A deliberately looping mock model triggers `StagnationError` within the configured turn threshold in a test.
- 100% of turns in an integration test produce audit entries queryable via the existing `read_audit_log` tool.

# S0012: INDUSTRIAL FLOW ORCHESTRATION (v3)

## 1. STATEMENT OF INTENT
- INTENT: Harden the Forge facility against state corruption by enforcing correctness at the tool layer, making invalid state transitions mechanically impossible rather than relying on agent prompt compliance.
- GOAL: Establish a tool-enforced state machine, role-gated access control, and scope isolation as the foundation for a human-gated interactive flow.
- PRINCIPLE: **The Truth Chain.** Separate high-frequency execution state (Pulse) from durable governance state (Manifest). Make invalid states unrepresentable.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 Tool-Enforced State Machine
- Ubiquitous: The Furnace SHALL expose a `transition_task` tool that validates state transitions against a hardcoded state machine before applying them.
- Ubiquitous: The Furnace SHALL expose a `transition_pulse_phase` tool that validates work-loop transitions against a hardcoded state machine (PulseMachine).
- Ubiquitous: The `transition_task` tool SHALL require a `from_status` parameter as an optimistic concurrency guard; if the current status does not match `from_status`, the transition SHALL be rejected.
- Ubiquitous: The system SHALL define and enforce the following legal task status transitions:
  - Ubiquitous: The system SHALL allow the transition PROPOSED → APPROVED (Governor only, requires Director approval record).
  - Ubiquitous: The system SHALL allow the transition APPROVED → PENDING (Governor only, enters production queue).
  - Ubiquitous: The system SHALL allow the transition PENDING → READY (Governor only, via automatic dependency resolution).
  - Ubiquitous: The system SHALL allow the transition READY → IN_PROGRESS (Foreman only, starts execution pulse).
  - Ubiquitous: The system SHALL allow the transition IN_PROGRESS → REVIEW (Foreman only, after Auditor PASS).
  - Ubiquitous: The system SHALL allow the transition IN_PROGRESS → STUCK (Governor only, after failure_count ≥ 3).
  - Ubiquitous: The system SHALL allow the transition REVIEW → APPROVED (Chief only, PASS verdict).
  - Ubiquitous: The system SHALL allow the transition REVIEW → READY (Chief only, REWORK verdict).
  - Ubiquitous: The system SHALL allow the transition APPROVED → COMPLETED (forge merge only, durable integration).
  - Ubiquitous: The system SHALL allow the transition STUCK → READY (Governor only, after Planner resolves).
  - Ubiquitous: The system SHALL allow the transition STUCK → DEAD-LETTER (Governor only, after Planner determines task is impossible).
  - Ubiquitous: The system SHALL allow the transition DEAD-LETTER → PROPOSED (Planner only, new task created).
  - Ubiquitous: The system SHALL allow the transition Any → DEPRECATED (Governor/Planner only).
- Ubiquitous: The `patch_task` and `write_task` MCP tools SHALL be prohibited from modifying the `status` field directly; all status changes MUST go through `transition_task`.

### 2.2 Role-Gated Access Control (RE-23)
- Ubiquitous: The Furnace SHALL enforce a tool access matrix based on the `FORGE_AGENT_ROLE` environment variable (RE-23: Immutability enforced mechanically).
- Ubiquitous: Only the **GOVERNOR** role SHALL have access to `patch_manifest` for status fields and `transition_task` for automatic orchestration.
- Ubiquitous: Only the **PLANNER** role SHALL have access to `write_task` and `write_blueprint`.
- Ubiquitous: Only the **ANALYST** role SHALL have access to `write_specification`.

### 2.4 The Truth Chain — Source of Truth (RE-18)
- Ubiquitous: Task status resolution SHALL follow a strict hierarchy:
    1.  **Pulse Authority:** If an active pulse exists in `forge/_runtime/tasks/`, it is the absolute truth.
    2.  **Manifest Authority:** If no pulse exists, the `manifest.json` task ledger is the durable truth.
- Ubiquitous: Task definition files (JSON or Markdown) SHALL contain **no status or findings** field (RE-23: Immutable definitions).
- Ubiquitous: Specification and Blueprint status SHALL be **computed on read** based on their children.
- Ubiquitous: Project Vision SHALL be unique and stored in the manifest with statuses: DRAFT, PROPOSED, APPROVED.

### 2.5 Durable Archival
- Ubiquitous: `forge merge` SHALL move execution state to `forge/archives/` and persist the `COMPLETED` status into the `manifest.json` task ledger.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- **Archived Discovery:** GIVEN a merged task, WHEN its status is resolved, THEN the system returns `COMPLETED` from the manifest.
- **Pulse Priority:** GIVEN a task marked `READY` in the manifest, WHEN a pulse with status `IN_PROGRESS` exists, THEN status resolution returns `IN_PROGRESS`.
- **Automatic Release:** GIVEN a task in `PENDING` status, WHEN the Governor detects all dependencies are `COMPLETED`, THEN it automatically transitions to `READY` in the manifest.

### 3.2 Provable Properties (Invariants)
- Ubiquitous: P-1 (State Machine Legality): No task status SHALL ever be reached by a path absent from the hardcoded state machine (Section 2.1); `patch_task` and `write_task` SHALL NEVER alter `status` directly — every legal transition SHALL be traceable to a `transition_task` or `transition_pulse_phase` call.
- Ubiquitous: P-2 (Optimistic Concurrency): GIVEN two concurrent `transition_task` calls asserting the same `from_status`, exactly one SHALL succeed and the other SHALL receive `STATUS_MISMATCH`; no lost update SHALL ever corrupt task status.
- Ubiquitous: P-3 (Role-Gate Enforcement): No tool call SHALL succeed unless the calling agent's `FORGE_AGENT_ROLE` is present in that tool's access-matrix entry; every mismatch SHALL return `ACCESS_DENIED` and leave state unchanged.
- Ubiquitous: P-4 (Scope-Gate Enforcement): No agent (excepting GOVERNOR) SHALL successfully write to, transition, or append findings against a task outside the `global_id` named by its own `FORGE_TASK_SCOPE`; every mismatch SHALL return `SCOPE_VIOLATION`.
- Ubiquitous: P-5 (Truth Chain Precedence): Wherever an active pulse exists for a task, resolved status SHALL equal the pulse status — never the manifest status — until `forge merge` archives the pulse.
- Ubiquitous: P-6 (Definition Immutability): Task definition files SHALL contain zero `status` or `findings` fields at every point in their lifecycle, from creation by the Planner through archival.
- Ubiquitous: P-7 (Computed-on-Read Status): Specification and Blueprint status SHALL never exist as a stored field in the manifest; every read SHALL derive it fresh from child task states.
- Ubiquitous: P-8 (Durable Archival Guarantee): Once `forge merge` completes for a task, its `COMPLETED` status SHALL be resolvable from the manifest task ledger alone, with no dependency on the now-archived pulse.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Worktree-based runtime state synchronization (`sync_status_from_workspace`) — this function is removed entirely; state is centralized under `forge/_runtime/tasks/<global_id>/` in the main repository, not synced from worktrees (T04).
- Non-Goal: Continued support for legacy `Txxx.json` task definition files — fully migrated to `Txxx.md`; the JSON schema is removed and `SyncTool` exclusively supports Markdown task files (T09, T13).
- Non-Goal: A side-effecting, write-capable `forge sync` CLI command — removed entirely; `SyncTool` is a read-only audit component that reports inconsistencies as structured data and is prohibited from modifying any files (B001 §2.4, T13, T15).
- Non-Goal: Direct agent-initiated writes to the `status`/`phase` fields via `write_manifest`, `patch_task`, or `patch_pulse` — the tool is removed (`write_manifest`, T12) or the field is locked (`STATUS_FIELD_LOCKED`, T03) in favor of `transition_task` / `transition_pulse_phase`.
- Non-Goal: Automatic resolution of source-code or `manifest.json` merge conflicts, and the human-facing Crisis Dialogue / Blueprint Revision workflow for STUCK/DEAD-LETTER tasks — these mechanics belong to S0003 (Integration & Crisis Management); this spec only guarantees the state-machine transitions and the manifest-write precondition (`COMPLETED` persisted before archival).

### 4.2 Technical Constraints (RE-35)
- `AtomicTransaction`: existing Furnace file-locking mechanism, reused (not reinvented) to serialize concurrent `transition_task` calls (T01).
- `FORGE_AGENT_ROLE` / `FORGE_TASK_SCOPE`: existing environment-variable injection pattern, extended for role- and scope-gating rather than introducing a new authentication layer; the spawner injects both into every spawned agent process (T02, T03, T06).
- `WorkspaceManager::find_forge_root_from` / `find_forge_root`: existing facility-root resolution utility, reused by `SyncTool` and its `forge-cli` integration rather than duplicated (T13, T14).
- Pure Core mandate (RE-05/RE-31): the `StatusEngine` (`crates/forge-core/src/pure/graph_solver/`) and the `SyncTool` core (`crates/forge-core/src/sync/`) SHALL be implemented as pure, side-effect-free functions/modules with exhaustive unit tests reaching exactly 100% line coverage (T02, T05, T13).
- NDJSON: `append_finding` and `append_audit` append newline-delimited JSON records (`{"ts","agent","type","verdict"?,"details"}`) to per-task log files, extending the existing `audit.log` trace format rather than introducing a new one (T04).
- `SchemaValidator` "Lax Mode": transient state (`pulse.json`, `crisis.json`) SHALL parse successfully with unknown fields preserved on write-back, reusing and extending the existing `SchemaValidator` rather than a new parser (T04, T10).
- `task.md.template`: new template asset under `forge/assets/templates/`, mirroring the existing specification/blueprint Markdown template convention; `task.json` schema removed from `forge/assets/schemas/` and the `assets.rs` `SCHEMAS` array (T09).

### 4.3 Architectural Rationale
- Selected Approach: Enforce correctness at the tool layer (Furnace) via a hardcoded state machine, role/scope-gated middleware, and a layered Truth Chain (Pulse authority > Manifest authority > immutable task definition), so that invalid states are mechanically unrepresentable rather than dependent on agent prompt compliance (Statement of Intent; B001 §2.1).
- Alternatives Considered:
  - Path A — Triple-Write (pulse + manifest + task definition file) on every transition: implied as the initial design before task files were made immutable. Discarded because writing status/findings into shared task files caused merge conflicts across worktrees; superseded by 'Durable Multi-Write' (T11, pulse + manifest, task file written only as a temporary bridge) and finally 'Truth Chain Double-Write' (T08, pulse + manifest only, task file never touched) once task definitions became immutable.
  - Path B — Self-healing/side-effecting `SyncTool` that automatically repairs registry inconsistencies: rejected in favor of a strictly read-only audit component that only reports `SyncReport` data; automatic repair was judged too risky against the immutability/Truth-Chain guarantees this spec establishes (B001 §2.4, T13).
  - Path C — Continue relying on agent-side prompt compliance for status transitions (pre-v12 design): rejected as the root cause of the state-corruption problem this spec exists to solve (Statement of Intent, INTENT/GOAL).
- Expected Consequences:
  - Increased Furnace surface area (new tools: `transition_task`, `transition_pulse_phase`, `append_finding`, `append_audit`) in exchange for eliminating an entire class of prompt-compliance failures.
  - Every orchestrator component (Governor, Foreman) must migrate off direct status writes onto the transition tools; this rework is visible across T06 (deprecated) → T10/T11 (see Section 5).
  - Task dependency data (`depends_on`, `blocks`) moves out of task files into the manifest ledger, centralizing graph resolution in `DependencyResolver` reading only from the manifest (T09).
  - `SyncTool` becomes purely diagnostic: inconsistencies always surface to the Director as dashboard warnings (`forge status`) or hard aborts (`forge work`), never auto-corrected (T14).

## 5. TECHNICAL DEVIATIONS
- Deviation — SyncTool reversal from corrective to diagnostic: B001 §2.4 specifies `SyncTool` as read-only from the outset, yet the facility carried a pre-existing, side-effecting `forge sync` CLI command ("legacy side-effecting sync logic," per T15) through T13/T14's read-only refactor. T15 completely removes the standalone `forge sync` command and purges the associated side-effecting code paths from `forge-core`/`forge-cli`, replacing "sync as a corrective action" with "sync as a read-only, tool-enforced pre-flight gate/dashboard warning" invoked automatically inside `forge status` and `forge work` (T14). No task file states the rationale for why the legacy write-capable command existed or exactly when it was introduced — flagged as ungrounded beyond the fact of its removal.
- Deviation — T06 deprecated, requirements redistributed: T06 ("Harden orchestrator: automatic release and HITL gate flow") is marked DEPRECATED. Its requirements — Governor detects `APPROVED_TASK` and notifies the Director, Governor re-entrancy via registry state, spawner injection of `FORGE_AGENT_ROLE`/`FORGE_TASK_SCOPE` — are not simply dropped: overlapping ground is re-implemented using the hardened tool layer in T10 (Facility Schema Resilience & Recovery Protocol: Recovery Transitions, Strategic Rework Loop, PulsePhase orchestration) and T11 (Establish the Truth Chain & Durable Manifest Status: `get_task_status` hierarchy, Durable Multi-Write, `forge merge` persistence ordering). No task file records an explicit reason for the deprecation; it is inferable only from T10/T11 re-covering the same functional ground through `transition_task`/Truth Chain primitives instead of ad hoc Governor-side status tracking. The explicit "why" is flagged as ungrounded — not stated in any file read.
- Deviation — Staged narrowing of the write strategy within this same blueprint: B001 §2.2 frames the target state simply as "Task status authoritative in pulse.json... and manifest.json," but the actual implementation path passes through three distinct named strategies across tasks: an implied initial Triple-Write (pulse + manifest + task file, pre-T08), then T11's explicit 'Durable Multi-Write' (pulse + manifest, task file still written "temporarily... until T08 is complete"), then T08's final 'Truth Chain Double-Write' (pulse + manifest only, task file never touched, once task files are immutable). This is a deliberate, documented migration sequence rather than an unexplained deviation, but is called out because the blueprint's own architecture overview does not name the intermediate Multi-Write step.

## 6. SUCCESS CRITERIA
- Tool-Enforced Legality: 100% of task status changes are executed through `transition_task`; 100% of work-loop (pulse phase) transitions are executed through `transition_pulse_phase` (B001 §4; Section 2.1).
- Immutable Definitions: 0 `Txxx.md` files contain a `status` or `findings` field, at any point in the registry (Section 2.4; T08, T09).
- Truth Chain Resolution: `forge status` correctly reports `COMPLETED` for every archived task from the manifest alone, and the current `PulsePhase` for every active task from the pulse alone (Edge Cases: Archived Discovery, Pulse Priority).
- Automatic Promotion: 100% of `PENDING` tasks with all dependencies `COMPLETED` are automatically promoted to `READY` by the Governor without Director intervention (Edge Case: Automatic Release; Section 2.5; workflow_design.md §5.1).
- Durable Archival: 100% of `forge merge` runs persist the `COMPLETED` status into the `manifest.json` task ledger before the pulse is archived to `forge/archives/`, with 0 loss of durable state (Section 2.5; T04, T08, T11).
- Access Control Integrity: 100% of tool calls from an unauthorized role return `ACCESS_DENIED`, 100% of out-of-scope task writes return `SCOPE_VIOLATION`, and 100% of direct `status`-field write attempts via `patch_task`/`write_task` return `STATUS_FIELD_LOCKED` (Section 2.2; T02, T03).
- Registry Consistency Gate: `forge work` hard-aborts and spawns 0 agents whenever `SyncTool` detects any inconsistency during its pre-flight check (T14); `forge status` surfaces 100% of detected inconsistencies as dashboard warnings without blocking (T13, T14).
- Pure Core Coverage: The `StatusEngine` and `SyncTool` core modules each maintain exactly 100% line coverage via exhaustive unit tests (T05, T13).

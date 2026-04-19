# S0012: INDUSTRIAL FLOW ORCHESTRATION (v2)

## 1. STATEMENT OF INTENT
- INTENT: Harden the Forge facility against state corruption by enforcing correctness at the tool layer, making invalid state transitions mechanically impossible rather than relying on agent prompt compliance.
- GOAL: Establish a tool-enforced state machine, role-gated access control, and scope isolation as the foundation for a human-gated interactive flow.
- PRINCIPLE: Make invalid states unrepresentable. Agents keep their specialized roles and fresh-context adversarial review, but the tooling prevents deviation and guarantees recoverability.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 Tool-Enforced State Machine
- Ubiquitous: The Furnace SHALL expose a `transition_task` tool that validates state transitions against a hardcoded state machine before applying them.
- Ubiquitous: The `transition_task` tool SHALL require a `from_status` parameter as an optimistic concurrency guard; if the current status does not match `from_status`, the transition SHALL be rejected.
- Ubiquitous: The system SHALL define the following legal task status transitions:
  - PENDING → READY (Governor only, via dependency resolution)
  - READY → IN_PROGRESS (Foreman only)
  - IN_PROGRESS → REVIEW (Foreman only, after Auditor PASS)
  - IN_PROGRESS → STUCK (Governor only, after failure_count ≥ 3)
  - REVIEW → PROPOSED (Chief only, PASS verdict)
  - REVIEW → READY (Chief only, REWORK verdict)
  - PROPOSED → APPROVED (Governor only, requires Director approval record)
  - PROPOSED → READY (Governor only, Director rework, rework_count < 3)
  - PROPOSED → STUCK (Governor only, Director rework, rework_count ≥ 3)
  - PROPOSED → IN_PROGRESS (Governor only, recovery transition)
  - STUCK → READY (Governor only, after Planner resolves)
  - STUCK → IN_PROGRESS (Governor only, recovery transition)
  - STUCK → DEAD-LETTER (Governor only, after Planner determines task is impossible)
  - DEAD-LETTER → DEPRECATED (Governor only, task abandoned)
  - APPROVED → COMPLETED (forge merge only)
  - Any → DEPRECATED (Governor only)
  - Any → DEAD-LETTER (Governor only)
- Ubiquitous: The `patch_task` and `write_task` MCP tools SHALL be prohibited from modifying the `status` field directly; all status changes MUST go through `transition_task`.
- Ubiquitous: The `write_manifest` MCP tool SHALL be removed from the Furnace toolset entirely; manifest mutations SHALL only occur through `patch_manifest` restricted to non-specification paths.

### 2.2 Role-Gated Access Control (RE-23)
- Ubiquitous: The Furnace SHALL read the `FORGE_AGENT_ROLE` environment variable to determine the calling agent's role.
- Ubiquitous: The Furnace SHALL enforce a tool access matrix, rejecting tool calls that are not permitted for the calling role (RE-23: Immutability is enforced mechanically — operational agents cannot call write_specification or write_blueprint).
- Ubiquitous: The tool access matrix SHALL be defined as:
  - SMITH: [read_task, read_pulse, patch_pulse, read_specification, read_blueprint, append_audit] + system tools
  - INSPECTOR: [read_task, read_pulse, patch_pulse, append_finding, read_specification, read_blueprint, append_audit] + system tools
  - AUDITOR: [read_task, read_pulse, patch_pulse, append_finding, read_specification, read_blueprint, append_audit] + system tools
  - FOREMAN: [read_task, read_pulse, patch_pulse, transition_task, append_finding, read_specification, read_blueprint, sync_facility, append_audit] + system tools
  - CHIEF: [read_task, read_pulse, patch_pulse, transition_task, append_finding, read_specification, read_blueprint, append_audit] + system tools
  - PLANNER: [read_task, read_pulse, patch_pulse, write_task, write_blueprint, write_specification, patch_manifest, read_specification, read_blueprint, append_audit] + system tools
  - ANALYST: [read_task, read_pulse, patch_pulse, write_specification, patch_manifest, read_specification, read_blueprint, append_audit] + system tools
  - GOVERNOR: [read_manifest, patch_manifest, transition_task, read_task, read_pulse, write_pulse, patch_pulse, sync_facility] + system tools
- Event-driven: When an agent calls a tool not in its permitted set, the Furnace SHALL return an error: "ACCESS_DENIED: Role {ROLE} is not permitted to call {TOOL}."

### 2.3 Scope-Gated Isolation (RE-11)
- Ubiquitous: The Furnace SHALL read the `FORGE_TASK_SCOPE` environment variable (containing the `global_id`) to determine the calling agent's assigned task (RE-11: Containment).
- Event-driven: When an agent attempts to write to a task file outside its assigned scope, the Furnace SHALL reject the operation with: "SCOPE_VIOLATION: Agent scoped to {SCOPE} cannot modify {TARGET}."
- Ubiquitous: Scope enforcement SHALL apply to `patch_task`, `write_task`, `transition_task`, `patch_pulse`, and `append_finding`.
- Optional: The GOVERNOR role SHALL be exempt from scope restrictions as it manages cross-task orchestration.

### 2.4 Computed Status — Single Source of Truth (RE-18)
- Ubiquitous: Blueprint and Specification status fields SHALL be removed from `manifest.json` and computed on read via `StatusEngine` (RE-18: Registry Primacy — the task JSON files become the sole authoritative source).
- Ubiquitous: The `sync` command SHALL become a read-only reporter that validates consistency without modifying the manifest's specification hierarchy.
- Ubiquitous: Task status SHALL be authoritative only in the individual task JSON files (`Txxx.json`); the manifest task ledger SHALL store only `{id, title}` without status.
- Ubiquitous: The `read_manifest` tool SHALL return computed effective statuses inline so agents see a consistent view.

### 2.5 Centralized Runtime State — Per-Task Directory (RE-42)
- Ubiquitous: ALL runtime state for a task SHALL reside in `forge/.runtime/tasks/<global_id>/` in the main repository.
- Ubiquitous: Directory contents:
  - `pulse.json` — coordination state (assigned_role, failure_count, rework_count, current_phase). **JSON** — mutable, schema-validated, atomic read-modify-write.
  - `crisis.json` — crisis context (STUCK/DEAD-LETTER only). **JSON** — mutable, schema-validated.
  - `audit.log` — MCP tool call trace (tool, parameters, result, duration_ms, global_id, requirement_id, caller). **NDJSON** — append-only, one record per line, never modified.
  - `findings.log` — structured agent records (verdicts, checkpoints, lessons, state changes). **NDJSON** — append-only, one record per line, never modified.
  - `agent_<role>_<timestamp>.log` — raw agent execution output from spawner. **Plain text** — append-only.
- Ubiquitous: The format split is intentional and non-negotiable: `.json` files are mutable state (read-modify-write, schema-validated). `.log` files are append-only (single `writeln!`, no schema validation on write, unbounded growth). These cannot be unified without losing either atomicity or append safety.
- Ubiquitous: Worktrees SHALL contain source code only — no `forge/.runtime/` directory in worktrees.
- Ubiquitous: The Furnace and spawner SHALL resolve all runtime paths relative to `FORGE_ROOT` + `global_id`, regardless of which worktree the agent runs in.
- Ubiquitous: Two tasks running in parallel write to separate `<global_id>/` directories — zero clash by design.
- Ubiquitous: `sync_status_from_workspace` SHALL be removed entirely — nothing to sync.
- Ubiquitous: `forge merge` archival SHALL move `forge/.runtime/tasks/<global_id>/` to `forge/archives/<global_id>/` atomically.

### 2.6 Referential Integrity
- Ubiquitous: The `write_task` tool SHALL validate that all `depends_on` references point to existing task IDs within the same blueprint.
- Ubiquitous: The `write_task` tool SHALL reject self-referencing `blocks` entries.
- Ubiquitous: The `transition_task` tool SHALL verify that dependency constraints are satisfied before allowing PENDING → READY transitions.

### 2.7 Governor Sovereignty & HITL Flow (RE-36, RE-37, RE-38)
- Ubiquitous: The Governor SHALL be the singular active persona across all control commands (`vision`, `plan`, `work`).
- Ubiquitous: Only the Governor SHALL interact with the human Director for status transitions and approval gates (RE-36: HITL Approval Gates).
- Event-driven: When a sub-agent pulse concludes, the system SHALL return TTY control to the Governor.
- State-driven: If an entity is in PROPOSED status, the Governor SHALL trigger a Human-in-the-Loop (HITL) gate for Director approval (RE-38: Chief Approval Gate — Chief must obtain human approval before APPROVED).
- Ubiquitous: Strategic sub-agents (Planner, Analyst) SHALL inherit the Governor's TTY for interactive dialogue.
- Ubiquitous: Production sub-agents (Smith, Auditor, Inspector) SHALL operate non-interactively with piped I/O (RE-54: Non-Blocking Autonomy).
- Ubiquitous: No code SHALL be merged into the main branch without manual execution of `forge merge` by the Director (RE-37: Manual Integration).

### 2.9 Immutable Task Files (Merge Conflict Elimination)
- Ubiquitous: Task JSON files (`Txxx.json`) SHALL be immutable after Planner creation — no agent or tool SHALL modify them during or after implementation (RE-23).
- Ubiquitous: The `status`, `findings`, and `review` fields SHALL be removed from task JSON files entirely; task files contain only definition data (id, title, ears_requirements, bdd_scenarios, depends_on, blocks).
- Ubiquitous: Task status SHALL be authoritative only in the pulse state (gitignored) and computed on read — never persisted in the task file.
- Ubiquitous: Findings SHALL be written to append-only audit logs (gitignored); review package SHALL live in the pulse state.
- Ubiquitous: `forge merge` SHALL NOT modify task JSON files — it merges code branches and archives pulse state only.
- Ubiquitous: `write_task` and `patch_task` SHALL be restricted to PLANNER role only; all other agents receive ACCESS_DENIED.
- Unwanted: If a task file is modified in a worktree branch, the merge SHALL fail with a protocol violation.

### 2.8 Idempotent Recovery (RE-37, RE-41, RE-42)
- Ubiquitous: Every tool call SHALL be atomic; a crash between two tool calls SHALL leave the registry in a valid, recoverable state.
- Ubiquitous: The Governor SHALL be re-entrant; restarting `forge work` after a crash SHALL resume from the current registry state without manual intervention (RE-41: Continuous Re-Scan).
- Ubiquitous: The `from_status` guard on `transition_task` SHALL prevent duplicate transitions on re-entry.
- Ubiquitous: The `transition_task` tool SHALL enforce the Stop-the-Line mandate: IN_PROGRESS → STUCK after 3 failures (RE-45).
- Ubiquitous: Soft Failures (rejected verdicts) SHALL preserve workspace state for incremental fixes; Hard Failures (crash, timeout) SHALL reset to last known Green state (RE-47: Incremental Rework).

### 2.10 Resilience & Forward Compatibility
- Ubiquitous: The facility SHALL implement a "Resilience Protocol" for all transient state (`pulse.json`, `crisis.json`).
- Ubiquitous: Transient schemas SHALL set `"additionalProperties": true` to allow for incremental feature evolution without blocking the Governor's synchronization loop.
- Ubiquitous: The Governor SHALL implement "Lax Validation" during synchronization; it SHALL successfully parse pulses containing unknown fields, preserving them during write-back without failing the pulse.
- Ubiquitous: Validation errors in transient state SHALL NOT result in a Hard Failure (HALT) unless the `context` field is missing or corrupted beyond recovery.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Invalid Transition: GIVEN a task in READY status, WHEN a Smith agent calls `transition_task(from=READY, to=COMPLETED)`, THEN the Furnace SHALL reject with "INVALID_TRANSITION".
- Role Violation: GIVEN a Smith agent, WHEN it calls `write_manifest`, THEN the Furnace SHALL reject with "ACCESS_DENIED".
- Scope Violation: GIVEN a Foreman scoped to S0003-B001-T07, WHEN it calls `patch_task` targeting S0014-B014-T09, THEN the Furnace SHALL reject with "SCOPE_VIOLATION".
- Optimistic Concurrency: GIVEN a task in IN_PROGRESS status, WHEN two agents race to call `transition_task(from=IN_PROGRESS, to=REVIEW)`, THEN exactly one SHALL succeed and the other SHALL fail with "STATUS_MISMATCH".
- Self-Reference: GIVEN a task definition where `blocks` contains its own ID, WHEN `write_task` is called, THEN the Furnace SHALL reject with "SELF_REFERENCE".
- Crash Recovery: GIVEN a Governor crash after spawning a Smith but before syncing status, WHEN `forge work` is restarted, THEN the Governor SHALL detect the IN_PROGRESS task and resume orchestration.
- Rejection Resumption: GIVEN a task in PROPOSED status, WHEN the Director rejects (N), THEN the Governor SHALL transition to READY and respawn the preceding agent with feedback.
- Immutable Task File: GIVEN a Smith agent in a worktree, WHEN it calls `patch_task` on its assigned task, THEN the Furnace SHALL reject with "ACCESS_DENIED" — task files are Planner-only.
- Zero Merge Conflict: GIVEN a worktree branch where agents only wrote to pulse state and audit logs, WHEN `forge merge` runs, THEN no merge conflict occurs on task JSON files.

### 3.2 Provable Properties (Invariants)
- Ubiquitous: P-1 (Transition Integrity): No task status change SHALL occur outside the `transition_task` tool.
- Ubiquitous: P-2 (Human Sovereignty): No PROPOSED → APPROVED transition SHALL occur without a Director approval record.
- Ubiquitous: P-3 (Role Isolation): No agent SHALL successfully invoke a tool outside its permitted set.
- Ubiquitous: P-4 (Scope Isolation): No agent SHALL successfully modify state outside its assigned task scope.
- Ubiquitous: P-5 (Concurrency Safety): Concurrent `transition_task` calls on the same task SHALL be serialized; at most one SHALL succeed.
- Ubiquitous: P-6 (Recoverability): The registry SHALL be in a valid state after any single tool call, regardless of subsequent crashes.
- Ubiquitous: P-7 (Referential Integrity): No task SHALL reference a non-existent dependency or block itself.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Changing the agent role hierarchy (Foreman/Smith/Inspector/Auditor/Chief remain distinct).
- Non-Goal: Automatic merge of APPROVED tasks (manual `forge merge` is preserved).
- Non-Goal: Parallel task execution (sequential integrity is maintained).

### 4.2 Migration Strategy
- Ubiquitous: The existing `write_manifest` tool SHALL be removed in a single atomic task.
- Ubiquitous: The existing `patch_task` status writes SHALL be redirected to `transition_task` with a deprecation warning period of zero (hard cutover).
- Existing task files with self-referencing blocks or duplicate dependencies SHALL be cleaned up as a prerequisite task.

### 4.3 Alternative Exploration
- Path A: Soft enforcement (log violations, don't reject) — Discarded: agents ignore warnings; hard rejection is the only reliable enforcement.
- Path B: Hard tool-layer enforcement (Selected) — Rationale: invalid states become mechanically impossible; no reliance on prompt compliance.

## 5. SUCCESS CRITERIA
- Transition Enforcement: 100% of status changes go through `transition_task` with valid from/to pairs.
- Role Enforcement: 0% of tool calls succeed outside the role access matrix.
- Scope Enforcement: 0% of cross-task writes succeed for scoped agents.
- Recovery: `forge work` can be killed and restarted at any point without manual registry repair.
- Zero Manual Registry Fixes: The Director never needs to hand-edit manifest.json or task JSON files to recover from agent errors.

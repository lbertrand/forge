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

# B001: TOOL-ENFORCED INDUSTRIAL FLOW

## 1. OBJECTIVE
Implement tool-layer enforcement of state transitions, role-based access control, scope isolation, and the **Truth Chain** status model to make registry corruption mechanically impossible while preserving the multi-agent adversarial review architecture.

## 2. TECHNICAL DESIGN

### 2.1 Architecture Overview

**Layer 1: Furnace Enforcement (MCP Server)**
- New `transition_task` tool with hardcoded state machine and `from_status` optimistic concurrency guard.
- New `transition_pulse_phase` tool for validated transient work-loop transitions.
- Role-gated and Scope-gated middleware for strict access control and containment (RE-11, RE-23).
- Immutability of task definition files enforced by restricting `write_task` and `patch_task` to the **PLANNER** role only.
- ANALYST role granted exclusive access to `write_specification`.

**Layer 2: Registry Durability (forge-core)**
- **The Truth Chain:** 
    - Task status authoritative in `pulse.json` while active.
    - **Pulse Phase:** Explicit `PulsePhase` enum in `pulse.json` tracks micro-transitions (IMPLEMENTATION, INSPECTION, AUDIT, REVIEW).
    - **Determinism:** Agent Roles are derived from `PulsePhase`, ensuring a single source of truth for orchestration.
    - Task status authoritative in `manifest.json` for durable states (`PROPOSED`, `APPROVED`, `PENDING`, `READY`, `COMPLETED`, `DEPRECATED`, `DEAD-LETTER`).
- Task JSON files (`Txxx.json`) stripped of `status` and `findings` fields.
- `get_task_status` resolver updated to prioritize Pulse state and fall back to Manifest state.
- Blueprint/Specification status fields removed from manifest and computed on read.
- Project Vision status stored in manifest (DRAFT, PROPOSED, APPROVED).

**Layer 3: Orchestration Hardening (forge-cli)**
- Governor uses `transition_task` exclusively for all status changes.
- Foreman uses `transition_pulse_phase` exclusively for work-loop transitions.
- `forge merge` updated to persist the `COMPLETED` status into `manifest.json` before pulse archival.
- Automatic release logic: Governor automatically transitions `PENDING` tasks to `READY` in the manifest once all dependencies are `COMPLETED`.

### 2.3 State Machine Definition

**Global Status Transitions (Registry)**
```
PROPOSED (Manifest) ────[Director Y]────────────→ APPROVED (Manifest)
APPROVED (Manifest) ────[Governor]──────────────→ PENDING (Manifest)
PENDING (Manifest) ─────[Governor: deps met]────→ READY (Manifest)
READY (Manifest) ───────[Foreman starts]────────→ IN_PROGRESS (Pulse: IDLE -> IMPLEMENTATION)
IN_PROGRESS (Pulse) ────[Auditor PASS]──────────→ REVIEW (Pulse: REVIEW_PENDING -> REVIEW)
IN_PROGRESS (Pulse) ────[Failure Count ≥ 3]─────→ STUCK (Pulse)
REVIEW (Pulse) ─────────[Chief PASS]────────────→ APPROVED (Pulse: REVIEW -> PROPOSED)
REVIEW (Pulse) ─────────[Chief REWORK]──────────→ READY (Pulse: REVIEW -> REWORK_REQUIRED)
APPROVED (Pulse) ───────[forge merge]───────────→ COMPLETED (Manifest)
STUCK (Pulse) ──────────[Planner resolves]──────→ READY (Pulse)
STUCK (Pulse) ──────────[Planner impossible]────→ DEAD-LETTER (Manifest)
```

**Internal Pulse Phase Loop (Transient)**
```
IDLE ───────────[Director: Y]─────────→ IMPLEMENTATION (Smith)
IMPLEMENTATION ──[Smith]──────────────→ INSPECTION_PENDING
INSPECTION_PEND ─[Director: Y]─────────→ INSPECTION (Inspector)
INSPECTION ──────[Inspector: PASS]─────→ AUDIT_PENDING
INSPECTION ──────[Inspector: FAIL]─────→ REWORK_REQUIRED
AUDIT_PENDING ───[Director: Y]─────────→ AUDIT (Auditor)
AUDIT ───────────[Auditor: PASS]──────→ REVIEW_PENDING
AUDIT ───────────[Auditor: FAIL]──────→ REWORK_REQUIRED
REVIEW_PENDING ──[Director: Y]─────────→ REVIEW (Chief)
REVIEW ──────────[Chief: PASS]────────→ PROPOSED
REVIEW ──────────[Chief: REWORK]──────→ REWORK_REQUIRED
REWORK_REQUIRED ─[Director: Y]─────────→ IMPLEMENTATION
```

### 2.4 SyncTool: Read-Only Registry Audit
- Ubiquitous: The `SyncTool` SHALL act as the facility's consistency guard, ensuring the Registry (manifest + pulse) accurately reflects the physical state of the workspace.
- Ubiquitous: The `SyncTool` SHALL use `WorkspaceManager::find_forge_root_from` to determine the facility root.
- Ubiquitous: The `SyncTool` SHALL be prohibited from modifying any files; it SHALL report inconsistencies as structured data (`SyncReport`).
- Ubiquitous: The `SyncTool` SHALL identify and report the following inconsistency types: `MissingSpecification`, `CorruptedSpecification`, `MissingBlueprint`, `CorruptedBlueprint`, `MissingTask`, `CorruptedTask`, `UntrackedTask`, `DanglingDependency`, `SelfReference`, `DanglingBlock`.
- Event-driven: When `forge status` is executed, the orchestrator SHALL run the `SyncTool` and display inconsistencies as informative warnings.
- Event-driven: When `forge work` is executed, the orchestrator SHALL run the `SyncTool` and SHALL hard abort if any inconsistencies are detected.

## 3. BDD SCENARIOS

- GIVEN a merged task with an archived pulse, WHEN its status is requested, THEN the system returns `COMPLETED` from the manifest.
- GIVEN a task marked `READY` in the manifest, WHEN a FOREMAN starts work, THEN its status in the pulse becomes `IN_PROGRESS`, overriding the manifest.
- GIVEN a task with status `APPROVED` in the pulse, WHEN `forge merge` is executed, THEN its status in the manifest becomes `COMPLETED` and the pulse is archived.
- GIVEN an agent attempting to set `phase` via `patch_pulse`, WHEN the call is processed, THEN the Furnace returns ACCESS_DENIED.
- GIVEN a corrupted task file (invalid JSON/Markdown) WHEN `SyncTool::sync()` is called THEN it returns a SyncReport containing a `CorruptedTask` inconsistency.

## 4. SUCCESS CRITERIA
- 100% of status changes go through `transition_task`.
- 100% of work-loop transitions go through `transition_pulse_phase`.
- No `status` field exists in `Txxx.json` or `Txxx.md` files.
- `forge status` correctly reports `COMPLETED` for archived tasks and surfaces the current `PulsePhase` for active ones.
- `forge work` prompts the Director to release `READY` tasks based on dependency completion.
- `transition_task` implements 'Truth Chain Double-Write' (Manifest + Pulse) once task definition files are immutable.
- `SyncTool` identifies all missing, untracked, and corrupted registry files with 100% line coverage in `forge-core`.
# B001: TOOL-ENFORCED INDUSTRIAL FLOW

## 1. OBJECTIVE
Implement tool-layer enforcement of state transitions, role-based access control, scope isolation, and the **Truth Chain** status model to make registry corruption mechanically impossible while preserving the multi-agent adversarial review architecture.

## 2. TECHNICAL DESIGN

### 2.1 Architecture Overview

**Layer 1: Furnace Enforcement (MCP Server)**
- New `transition_task` tool with hardcoded state machine and `from_status` optimistic concurrency guard.
- Role-gated and Scope-gated middleware for strict access control and containment (RE-11, RE-23).
- Immutability of task definition files enforced by restricting `write_task` and `patch_task` to the **PLANNER** role only.
- ANALYST role granted exclusive access to `write_specification`.

**Layer 2: Registry Durability (forge-core)**
- **The Truth Chain:** 
    - Task status authoritative in `pulse.json` while active.
    - Task status authoritative in `manifest.json` for durable states (`PROPOSED`, `APPROVED`, `PENDING`, `READY`, `COMPLETED`, `DEPRECATED`, `DEAD-LETTER`).
- Task JSON files (`Txxx.json`) stripped of `status` and `findings` fields.
- `get_task_status` resolver updated to prioritize Pulse state and fall back to Manifest state.
- Blueprint/Specification status fields removed from manifest and computed on read.
- Project Vision status stored in manifest (DRAFT, PROPOSED, APPROVED).

**Layer 3: Orchestration Hardening (forge-cli)**
- Governor uses `transition_task` exclusively for all status changes.
- `forge merge` updated to persist the `COMPLETED` status into `manifest.json` before pulse archival.
- Automatic release logic: Governor automatically transitions `PENDING` tasks to `READY` in the manifest once all dependencies are `COMPLETED`.

### 2.3 State Machine Definition

```
PROPOSED (Manifest) ────[Director Y]────────────→ APPROVED (Manifest)
APPROVED (Manifest) ────[Governor]──────────────→ PENDING (Manifest)
PENDING (Manifest) ─────[Governor: deps met]────→ READY (Manifest)
READY (Manifest) ───────[Foreman starts]────────→ IN_PROGRESS (Pulse)
IN_PROGRESS (Pulse) ────[Auditor PASS]──────────→ REVIEW (Pulse)
IN_PROGRESS (Pulse) ────[Failure Count ≥ 3]─────→ STUCK (Pulse)
REVIEW (Pulse) ─────────[Chief PASS]────────────→ APPROVED (Pulse)
REVIEW (Pulse) ─────────[Chief REWORK]──────────→ READY (Pulse)
APPROVED (Pulse) ───────[forge merge]───────────→ COMPLETED (Manifest)
STUCK (Pulse) ──────────[Planner resolves]──────→ READY (Pulse)
STUCK (Pulse) ──────────[Planner impossible]────→ DEAD-LETTER (Manifest)
```

## 3. BDD SCENARIOS

- GIVEN a merged task with an archived pulse, WHEN its status is requested, THEN the system returns `COMPLETED` from the manifest.
- GIVEN a task marked `READY` in the manifest, WHEN a FOREMAN starts work, THEN its status in the pulse becomes `IN_PROGRESS`, overriding the manifest.
- GIVEN a task with status `APPROVED` in the pulse, WHEN `forge merge` is executed, THEN its status in the manifest becomes `COMPLETED` and the pulse is archived.

## 4. SUCCESS CRITERIA
- 100% of status changes go through `transition_task`.
- No `status` field exists in `Txxx.json` files.
- `forge status` correctly reports `COMPLETED` for archived tasks.
- `forge work` autonomously releases `READY` tasks based on dependency completion.

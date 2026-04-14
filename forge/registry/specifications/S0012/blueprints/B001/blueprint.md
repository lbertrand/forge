# B001: TOOL-ENFORCED INDUSTRIAL FLOW

## 1. OBJECTIVE
Implement tool-layer enforcement of state transitions, role-based access control, scope isolation, and computed status to make registry corruption mechanically impossible while preserving the multi-agent adversarial review architecture.

## 2. TECHNICAL DESIGN

### 2.1 Architecture Overview

The implementation is organized into three layers:

**Layer 1: Furnace Enforcement (MCP Server)**
- New `transition_task` tool with hardcoded state machine and `from_status` optimistic concurrency guard (RE-33, RE-35: HITL gates enforced mechanically).
- Role-gated middleware in `tool_manager.rs` that reads `FORGE_AGENT_ROLE` and enforces the access matrix before dispatching any tool call (RE-21: Specification Immutability enforced at tool layer).
- Scope-gated middleware that reads `FORGE_TASK_SCOPE` and rejects cross-task writes (RE-9: Containment enforced at tool layer).
- New `append_finding` tool for atomic finding appends (no read-modify-write).
- New `append_audit` tool for append-only audit log writes.
- Removal of `write_manifest` tool; `patch_manifest` restricted to `config.*` and `production_schedule` paths only.
- `patch_task` and `write_task` modified to reject writes to the `status` field (enforced at the tool layer).
- `write_task` and `patch_task` restricted to PLANNER role only — all other agents receive ACCESS_DENIED (task files are immutable after Planner creation, never modified by forge merge).

**Layer 2: Registry Simplification (forge-core)**
- Remove `status` from `BlueprintEntry` and `SpecificationEntry` in manifest.json; compute on read via `StatusEngine` (RE-16: Registry Primacy).
- Remove `status` from `TaskEntry` in manifest.json; read from authoritative task JSON files.
- `read_manifest` returns computed effective statuses inline.
- `sync` command becomes read-only consistency reporter.
- Referential integrity validation in `write_task`: dependency existence checks, self-reference rejection, duplicate dependency dedup.
- Access matrix defined as a pure function in forge-core (RE-28: Architectural Purity — business logic in Pure Core).

**Layer 3: Orchestration Hardening (forge-cli)**
- Governor uses `transition_task` exclusively for all status changes (RE-33: HITL Approval Gates).
- Spawner injects `FORGE_AGENT_ROLE` and `FORGE_TASK_SCOPE` environment variables (RE-9: Containment).
- Pulse state stripped to `{assigned_role, failure_count, rework_count, current_phase}` (RE-38: Baton Persistence — minimal but sufficient).
  - `failure_count`: increments on Smith/Inspector/Auditor failure → STUCK at ≥ 3.
  - `rework_count`: increments on Director Y at HITL gate → STUCK at ≥ 3 (bounded rework loop).
- All runtime state centralized under `forge/.runtime/tasks/<global_id>/` in main repo — pulse.json, findings.log, audit.log, crisis.json, agent logs. Furnace uses `FORGE_ROOT` + `global_id` to resolve paths. Zero clash when multiple tasks run in parallel.
- Worktrees contain source code only — no `forge/.runtime/` directory created in worktrees.
- HITL gate flow: PROPOSED detection → Director prompt → `transition_task(PROPOSED → APPROVED)` or `transition_task(PROPOSED → READY)` (rework_count < 3) or `transition_task(PROPOSED → STUCK)` (rework_count ≥ 3) (RE-34, RE-35).
- Governor re-entrant loop with crash recovery (RE-37: Continuous Re-Scan).
- Stop-the-Line: IN_PROGRESS → STUCK after 3 failures (RE-41).
- Production agents operate non-interactively (RE-48: Non-Blocking Autonomy).
- **Lax Validation:** Governor synchronization loop SHALL implement "Lax Validation" for transient state (`pulse.json`, `crisis.json`). It SHALL successfully parse pulses containing unknown fields, preserving them during write-back without failing the pulse.

### 2.2 I/O Boundary & Trait Abstractions (RE-51, RE-52)
- Agent process spawning (`tokio::process::Command`): Trait: `AgentExecutor` | Real impl: `executor.rs` | Test double: `MockAgentExecutor` — defined in S0015.
- All other layers (transition_task, role gates, scope gates) are pure logic with no I/O boundary.

### 2.3 State Machine Definition

```
PENDING ──[Governor: deps satisfied]────────────→ READY
READY ──[Foreman: work begins]──────────────────→ IN_PROGRESS
IN_PROGRESS ──[Foreman: Auditor PASS]───────────→ REVIEW
IN_PROGRESS ──[Governor: failure_count ≥ 3]─────→ STUCK
REVIEW ──[Chief: PASS]──────────────────────────→ PROPOSED
REVIEW ──[Chief: REWORK]────────────────────────→ READY
PROPOSED ──[Governor: Director Y]───────────────→ APPROVED
PROPOSED ──[Governor: Director N, rework_count < 3]→ READY
PROPOSED ──[Governor: Director N, rework_count ≥ 3]→ STUCK
PROPOSED ──[Governor: Recovery transition]──────→ IN_PROGRESS
APPROVED ──[forge merge]────────────────────────→ COMPLETED
STUCK ──[Governor: Planner resolves]────────────→ READY
STUCK ──[Governor: Recovery transition]─────────→ IN_PROGRESS
STUCK ──[Governor: Planner → impossible]────────→ DEAD-LETTER
DEAD-LETTER ──[Governor: Blueprint revised]─────→ PENDING (new task)
DEAD-LETTER ──[Governor: task abandoned]────────→ DEPRECATED
Any ──[Governor]────────────────────────────────→ DEPRECATED
Any ──[Governor]────────────────────────────────→ DEAD-LETTER
```

### 2.4 Role Access Matrix

| Tool | SMITH | INSPECTOR | AUDITOR | FOREMAN | CHIEF | PLANNER | ANALYST | GOVERNOR |
|------|-------|-----------|---------|---------|-------|---------|---------|----------|
| read_manifest | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| patch_manifest | | | | | | ✓ | ✓ | ✓ |
| read_task | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| write_task | | | | | | ✓ | | |
| patch_task | | | | | | ✓ | | |
| transition_task | | | | ✓* | ✓* | | | ✓ |
| append_finding | | ✓ | ✓ | ✓ | ✓ | | | |
| append_audit | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | |
| read_pulse | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| write_pulse | | | | | | | | ✓ |
| patch_pulse | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| read_specification | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| write_specification | | | | | | ✓ | ✓ | |
| read_blueprint | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| write_blueprint | | | | | | ✓ | | |
| sync_facility | | | | ✓ | | | | ✓ |

*Foreman: only IN_PROGRESS→REVIEW, READY→IN_PROGRESS. Chief: only REVIEW→PROPOSED, REVIEW→READY.

### 2.5 Provable Properties (Invariants)
- P-1 (Transition Integrity): No task status change occurs outside `transition_task`.
- P-2 (Human Sovereignty): PROPOSED → APPROVED requires Director approval record.
- P-3 (Role Isolation): Tool calls outside the access matrix are rejected.
- P-4 (Scope Isolation): Cross-task writes are rejected for scoped agents.
- P-5 (Concurrency Safety): Concurrent transitions are serialized via file lock + from_status guard.
- P-6 (Recoverability): Registry is valid after any single tool call.
- P-7 (Referential Integrity): No dangling dependencies or self-references.

### 2.6 Hyrum's Law Awareness
- `transition_task` error codes (INVALID_TRANSITION, STATUS_MISMATCH, ACCESS_DENIED, SCOPE_VIOLATION) are observable API — do not change string values without a migration.

### 2.7 External Dependencies (RE-32)
- No new dependencies. All layers use existing `forge-core`, `forge-cli`, `furnace` crates.

## 3. BDD SCENARIOS

- GIVEN a Smith agent, WHEN it calls `transition_task`, THEN the Furnace rejects with ACCESS_DENIED (Smith cannot transition).
- GIVEN a Foreman scoped to S0003-B001-T07, WHEN it calls `patch_task` on S0014-B014-T09, THEN the Furnace rejects with SCOPE_VIOLATION.
- GIVEN a task in READY status, WHEN `transition_task(from=READY, to=COMPLETED)` is called, THEN the Furnace rejects with INVALID_TRANSITION.
- GIVEN a task in IN_PROGRESS, WHEN two Foremen race `transition_task(from=IN_PROGRESS, to=REVIEW)`, THEN exactly one succeeds.
- GIVEN a Governor crash mid-pulse, WHEN `forge work` restarts, THEN it resumes from current registry state without manual repair.
- GIVEN a task with `blocks: ["T02"]` where T02 is the task's own ID, WHEN `write_task` is called, THEN the Furnace rejects with SELF_REFERENCE.
- GIVEN a PROPOSED task, WHEN the Director approves (Y), THEN `transition_task(PROPOSED → APPROVED)` succeeds and the Governor exits.
- GIVEN a PROPOSED task, WHEN the Director reworks (N), THEN `transition_task(PROPOSED → READY)` succeeds and the Governor respawns the Foreman.

## 4. SUCCESS CRITERIA
- 100% of status changes go through `transition_task`.
- 0% of tool calls succeed outside the role access matrix.
- 0% of cross-task writes succeed for scoped agents.
- `forge work` survives kill-and-restart at any point.
- Zero manual registry edits required to recover from agent errors.

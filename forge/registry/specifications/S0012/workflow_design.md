# Forge Industrial Workflow: Operational Design (v10)

This document is the definitive master manual for the Forge facility's loops and state transitions. The key change from v9 is that **correctness is enforced at the tool layer**, not by agent prompt compliance.

## 1. Enforcement Architecture

### 1.1 The Three Walls
Every agent operates inside three enforcement boundaries, all checked by the Furnace MCP server before any tool call executes:

| Wall | Mechanism | Error |
|------|-----------|-------|
| **State Machine** | `transition_task` validates from→to pairs against hardcoded rules | INVALID_TRANSITION |
| **Role Gate** | `FORGE_AGENT_ROLE` env var checked against access matrix | ACCESS_DENIED |
| **Scope Gate** | `FORGE_TASK_SCOPE` env var checked against target task ID | SCOPE_VIOLATION |

An agent that tries to violate any wall gets a clear error and the operation is rejected. No state corruption occurs.

### 1.2 Status is Single-Source
- Task status lives **only** in `Txxx.json` files.
- Blueprint and Specification statuses are **computed on read** via `StatusEngine`.
- The manifest task ledger stores only `{id, title}` — no status field.
- `sync` is a read-only reporter, not a reconciler.

### 1.3 Pulse State is Minimal
The pulse JSON contains only:
- `assigned_role` — who goes next
- `failure_count` — for escalation decisions
- `current_phase` — for Governor context

All durable data (findings, memory, checkpoints) goes to append-only audit files and task findings arrays via `append_finding` and `append_audit` tools.

## 2. Primary Entry Points (Governor Orchestration)

| Command | Governor Phase | Active Sub-Agent | Mode | Exit Condition |
|---------|---------------|-----------------|------|----------------|
| `forge vision` | VISION | ANALYST | Strategic (TTY inherit) | Director Y or s |
| `forge plan` | PLANNING | PLANNER | Strategic (TTY inherit) | Director Y or s |
| `forge work` | PRODUCTION | FOREMAN | Production (piped I/O) | Task APPROVED, Idle, or s |

## 3. The Production Pulse (`forge work`)

### 3.1 Governor Loop
1. Read registry, compute effective READY tasks via `DependencyResolver`.
2. For each READY task (sequential, priority-ordered):
   a. Call `transition_task(PENDING → READY)` if promoted by dependency resolution.
   b. Spawn FOREMAN with `FORGE_AGENT_ROLE=FOREMAN` and `FORGE_TASK_SCOPE=<global_id>`.
3. After FOREMAN exits, check task status:
   - **PROPOSED** → Present HITL gate (Y/n/s)
   - **STUCK** → Spawn PLANNER for crisis session
   - **IN_PROGRESS** → Re-spawn FOREMAN (incomplete pulse)

### 3.2 Foreman Pulse
1. `transition_task(READY → IN_PROGRESS)` — claims the task.
2. Spawn SMITH (non-interactive, piped I/O).
3. On SMITH completion, spawn INSPECTOR.
4. On INSPECTOR pass, spawn AUDITOR.
5. On AUDITOR pass, `transition_task(IN_PROGRESS → REVIEW)`.
6. Spawn CHIEF for review package.
7. CHIEF calls `transition_task(REVIEW → PROPOSED)`.
8. FOREMAN exits. Governor detects PROPOSED.

### 3.3 HITL Gate
- **Y (Approve):** Governor calls `transition_task(PROPOSED → APPROVED)`. Command exits for manual `forge merge`.
- **N (Rework):** Governor calls `transition_task(PROPOSED → READY)` with feedback. Respawns FOREMAN.
- **S (Stand Down):** Governor exits. Task stays PROPOSED.

### 3.4 Crash Recovery
If the Governor crashes at any point:
- Task status reflects the last successful `transition_task` call.
- Restarting `forge work` reads current registry state and resumes.
- The `from_status` guard prevents duplicate transitions.
- No manual registry repair needed.

## 4. State Machine

```
PENDING ──[Governor: deps satisfied]──→ READY
READY ──[Foreman: work begins]──→ IN_PROGRESS
IN_PROGRESS ──[Foreman: work complete]──→ REVIEW
REVIEW ──[Chief: review complete]──→ PROPOSED
PROPOSED ──[Governor: Director approves]──→ APPROVED
PROPOSED ──[Governor: Director reworks]──→ READY
APPROVED ──[Governor: merge complete]──→ COMPLETED
IN_PROGRESS ──[Governor: 3 failures]──→ STUCK
STUCK ──[Governor: crisis resolved]──→ READY
Any ──[Governor]──→ DEPRECATED
Any ──[Governor]──→ DEAD-LETTER
```

## 5. Crisis Management
- **Trigger:** Governor detects STUCK (failure_count ≥ 3) or DEAD-LETTER finding.
- **Action:** Spawn PLANNER with TTY inheritance for interactive crisis session.
- **Resolution:** PLANNER updates task definition. Governor calls `transition_task(STUCK → READY)`.
- **Resumption:** Governor continues production loop.

## 6. Integration (`forge merge`)
1. Human launches `forge merge`.
2. CLI merges APPROVED branches into main in dependency order.
3. For each merged task: `transition_task(APPROVED → COMPLETED)`.
4. Archives pulse states and prunes worktrees.

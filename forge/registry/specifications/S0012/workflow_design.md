# Forge Industrial Workflow: Operational Design (v11)

This document is the definitive master manual for the Forge facility's loops and state transitions.
Key principle: **every path must either move forward or have a bounded escape hatch — no infinite loops.**

---

## 1. Enforcement Architecture

### 1.1 The Three Walls
Every agent operates inside three enforcement boundaries checked by the Furnace before any tool call:

| Wall | Mechanism | Error |
|------|-----------|-------|
| State Machine | `transition_task` validates from→to pairs | INVALID_TRANSITION |
| Role Gate | `FORGE_AGENT_ROLE` env var vs access matrix | ACCESS_DENIED |
| Scope Gate | `FORGE_TASK_SCOPE` env var vs target task ID | SCOPE_VIOLATION |

### 1.2 Single Source of Truth
- Task status: `Txxx.json` files only.
- Blueprint/Spec status: computed on read via `StatusEngine`.
- Manifest task ledger: `{id, title}` only — no status field.
- `sync`: read-only reporter, not a reconciler.

### 1.3 Centralized Runtime State — Per-Task Directory
```
forge/.runtime/
  tasks/
    <global_id>/              ← one directory per task, zero clash in parallel
      pulse.json              ← coordination (assigned_role, failure_count, rework_count, current_phase)
      audit.log               ← MCP tool call trace (existing format, moved here from global audit.log)
      findings.log            ← structured agent records: VERDICT/CHECKPOINT/LESSON/STATE_CHANGE (NDJSON)
      crisis.json             ← crisis context (STUCK/DEAD-LETTER only)
      agent_smith_<ts>.log    ← agent execution logs
      agent_foreman_<ts>.log
      ...
  workspaces/<global_id>/     ← git worktree (source code only, no .runtime/ inside)
  furnace.lock
```
Furnace and spawner resolve all paths via `FORGE_ROOT` + `global_id`.
Worktrees contain **source code only** — no `forge/.runtime/` directory.
`sync_status_from_workspace` eliminated entirely.
**Archiving:** `forge merge` moves `forge/.runtime/tasks/<global_id>/` → `forge/archives/<global_id>/`.

---

## 2. Complete State Machine

```
PENDING ──[Governor: deps satisfied]────────────→ READY
READY ──[Foreman: work begins]──────────────────→ IN_PROGRESS
IN_PROGRESS ──[Foreman: Auditor PASS]───────────→ REVIEW
IN_PROGRESS ──[Governor: failure_count ≥ 3]─────→ STUCK
REVIEW ──[Chief: PASS]──────────────────────────→ PROPOSED
REVIEW ──[Chief: REWORK]────────────────────────→ READY        ← Chief rework path
PROPOSED ──[Governor: Director Y]───────────────→ APPROVED
PROPOSED ──[Governor: Director N, rework_count < 3]→ READY     ← bounded rework
PROPOSED ──[Governor: Director N, rework_count ≥ 3]→ STUCK     ← escape hatch
PROPOSED ──[Governor: Director S]───────────────→ PROPOSED     (command exits, preserved)
APPROVED ──[forge merge]────────────────────────→ COMPLETED
STUCK ──[Governor: Planner resolves]────────────→ READY
STUCK ──[Governor: Planner → impossible]────────→ DEAD-LETTER
DEAD-LETTER ──[Governor: Blueprint revised]─────→ PENDING      ← new task created
DEAD-LETTER ──[Governor: task abandoned]────────→ DEPRECATED
Any ──[Governor]────────────────────────────────→ DEPRECATED
Any ──[Governor]────────────────────────────────→ DEAD-LETTER
```

**All loops are bounded:**
- Smith failures: `failure_count` → STUCK after 3 (RE-41)
- Director reworks: `rework_count` → STUCK after 3 (new)
- Chief reworks: `REVIEW → READY` (bounded by Smith failure_count)
- STUCK: always exits to READY, DEAD-LETTER, or DEPRECATED
- DEAD-LETTER: always exits to PENDING (new task), DEPRECATED, or stays (awaiting Blueprint revision)

---

## 3. Primary Entry Points

| Command | Phase | Active Agent | Mode | Exit Condition |
|---------|-------|-------------|------|----------------|
| `forge vision` | VISION | ANALYST | Strategic (TTY inherit) | Director Y or s |
| `forge plan` | PLANNING | PLANNER | Strategic (TTY inherit) | Director Y or s |
| `forge work` | PRODUCTION | FOREMAN | Production (piped I/O) | Task APPROVED, Idle, or s |

---

## 4. The Production Pulse (`forge work`)

### 4.1 Governor Loop
1. Read registry. Compute READY tasks via `DependencyResolver`.
2. For each READY task (sequential, priority-ordered):
   - Call `transition_task(PENDING → READY)` if promoted by dependency resolution.
   - Spawn FOREMAN with `FORGE_AGENT_ROLE=FOREMAN`, `FORGE_TASK_SCOPE=<global_id>`.
3. After FOREMAN exits, check task status:
   - **PROPOSED** → Present HITL gate (§4.3)
   - **STUCK** → Spawn PLANNER for crisis session (§4.5)
   - **IN_PROGRESS** → Re-spawn FOREMAN (incomplete pulse, crash recovery)
   - **DEAD-LETTER** → Spawn PLANNER for Blueprint revision (§4.6)

### 4.2 Foreman Pulse
```
transition_task(READY → IN_PROGRESS)
  → Spawn SMITH
    → SMITH PASS: Spawn INSPECTOR
      → INSPECTOR PASS: Spawn AUDITOR
        → AUDITOR PASS: transition_task(IN_PROGRESS → REVIEW)
          → Spawn CHIEF
            → CHIEF PASS: transition_task(REVIEW → PROPOSED) → FOREMAN exits
            → CHIEF REWORK: transition_task(REVIEW → READY) → FOREMAN exits
                            [Governor re-spawns FOREMAN; rework_count unchanged]
        → AUDITOR FAIL: failure_count++ → re-spawn SMITH (if < 3) or → STUCK
      → INSPECTOR FAIL: failure_count++ → re-spawn SMITH (if < 3) or → STUCK
    → SMITH FAIL: failure_count++ → re-spawn SMITH (if < 3) or → STUCK
```

**failure_count increments on:** Smith test failure, Inspector FAIL, Auditor FAIL.
**After 3 failures:** `transition_task(IN_PROGRESS → STUCK)`. Governor spawns PLANNER.

### 4.3 HITL Gate (PROPOSED)
- **Y (Approve):** `transition_task(PROPOSED → APPROVED)`. Governor exits. Director runs `forge merge`.
- **N (Rework, rework_count < 3):** `rework_count++`. `transition_task(PROPOSED → READY)`. Governor re-spawns FOREMAN with Director feedback in pulse context.
- **N (Rework, rework_count ≥ 3):** `transition_task(PROPOSED → STUCK)`. Governor spawns PLANNER — the task needs architectural review, not another implementation attempt.
- **S (Stand Down):** Governor exits. Task stays PROPOSED. Resume with `forge work`.

### 4.4 Crash Recovery
- Task status = last successful `transition_task` call.
- Restart `forge work` → Governor reads current status and resumes.
- `from_status` guard prevents duplicate transitions.
- No manual registry repair needed.

### 4.5 Crisis Management (STUCK)
1. Governor detects STUCK (`failure_count ≥ 3` or `rework_count ≥ 3`).
2. Spawn PLANNER with TTY inheritance.
3. PLANNER diagnoses: implementation problem or specification problem?
   - **Implementation problem:** PLANNER updates task `ears_requirements` / `bdd_scenarios`. `transition_task(STUCK → READY)`. Reset `failure_count = 0`, `rework_count = 0`. Governor resumes.
   - **Logically impossible:** PLANNER flags task. `transition_task(STUCK → DEAD-LETTER)`. Governor proceeds to §4.6.

### 4.6 Dead-Letter Resolution
1. Governor detects DEAD-LETTER.
2. Spawn PLANNER with TTY inheritance.
3. PLANNER and Director decide:
   - **Blueprint revision:** PLANNER creates replacement task(s) in Registry. Original task stays DEAD-LETTER (immutable). New tasks start at PENDING.
   - **Abandon:** `transition_task(DEAD-LETTER → DEPRECATED)`. Governor skips task.

---

## 5. Strategic Phases

### 5.1 forge vision
1. Governor spawns ANALYST (TTY inherit).
2. ANALYST elicits requirements, writes Specification, sets status PROPOSED.
3. ANALYST exits. Governor presents: `Approve this Specification? (Y/n/s)`
   - **Y:** `patch_manifest` → status APPROVED. Governor exits.
   - **N:** Governor records feedback, re-spawns ANALYST. *(No rework counter — Director is actively engaged.)*
   - **S:** Governor exits. Spec stays PROPOSED.

### 5.2 forge plan
1. Governor spawns PLANNER (TTY inherit).
2. PLANNER decomposes Spec into Blueprint + Tasks, sets Blueprint status PROPOSED.
3. PLANNER exits. Governor presents: `Approve this Blueprint? (Y/n/s)`
   - **Y:** Blueprint → APPROVED. Tasks → PENDING. Governor exits.
   - **N:** Governor records feedback, re-spawns PLANNER.
   - **S:** Governor exits. Blueprint stays PROPOSED.

---

## 6. Integration (`forge merge`)
1. Director runs `forge merge`.
2. CLI merges APPROVED branches into main in dependency order.
3. For each merged task: `transition_task(APPROVED → COMPLETED)`.
4. Archives pulse states. Prunes worktrees.

---

## 7. Loop Analysis — All Paths Are Bounded

| Loop | Escape Hatch | Bound |
|------|-------------|-------|
| Smith fails test | `failure_count` → STUCK | 3 failures |
| Inspector/Auditor FAIL | `failure_count` → STUCK | 3 failures |
| Chief REWORK | `failure_count` via Smith re-runs | 3 failures |
| Director reworks (N) | `rework_count` → STUCK | 3 reworks |
| STUCK | Planner resolves → READY or DEAD-LETTER | 1 Planner session |
| DEAD-LETTER | Planner creates new task or DEPRECATED | 1 Planner session |
| Vision/Plan rejection | Director actively engaged, no auto-loop | Human-bounded |

**No infinite loops exist.** Every cycle has a counter that escalates to a human-reviewed state (STUCK → Planner → Director) or a terminal state (DEPRECATED, DEAD-LETTER).

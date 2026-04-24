# Forge Industrial Workflow: Operational Design (v15)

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

### 1.2 The Truth Chain (Single Source of Truth)
Task status resolution follows a strict hierarchy to prevent Git conflicts while ensuring durability:

1.  **Execution Authority (`pulse.json`):** While a task is active, the pulse state is the absolute truth. It overrides the manifest.
2.  **Governance Authority (`manifest.json`):** If no active pulse exists, the manifest is the durable truth. It holds terminal states (`COMPLETED`, `DEPRECATED`) and governance states (`READY`, `APPROVED`, `PENDING`, `PROPOSED`).
3.  **Definition Immutability:** Task definition files (`Txxx.json` or `.md`) contain **zero status or findings**. They are immutable definitions managed by the Planner.

---

## 2. Strategic Iteration Loop (Vision & Planning)

Strategic phases (`forge vision` and `forge plan`) are **dialogue-driven**. The Governor facilitates an iterative exchange between the Director and a strategic sub-agent.

### 2.1 The Dialogue Pulse
1.  **Activation:** Governor spawns the strategic agent (ANALYST for vision, PLANNER for plan) with **TTY inheritance**.
2.  **Exchange:** Director and Agent engage in interactive dialogue to formulate/update the vision, specifications, or blueprints.
3.  **Drafting:** Agent uses specialized tools (`write_specification`, `write_blueprint`, `write_task`) to persist the work-in-progress.
4.  **Submission:** Agent exits. Governor detects the changes and presents the **HITL Gate (Y/n/s)**.
5.  **Iteration (The Rework Path):**
    - If **Y (Approve)**: Manifest is updated to `APPROVED`. Governor exits.
    - If **n (Rework)**: Governor records feedback and **immediately re-spawns the Agent** to continue the dialogue.
    - If **s (Stand Down)**: Manifest stays `PROPOSED`. Governor exits.

---

## 3. Production Lifecycle (Tasks)

Managed via `forge work`. Unlike strategic phases, the production loop is autonomous but subject to the **Truth Chain**.

```
PROPOSED (Manifest) ──[Governor HITL: Director Y]─→ APPROVED      (Durable: Manifest)
APPROVED (Manifest) ──[Governor: deps unsatisfied]→ PENDING       (Durable: Manifest)
PENDING (Manifest) ──[Governor: all deps COMPLETED]→ READY         (Durable: Manifest)
READY (Manifest) ──[Foreman: work begins]────────→ IN_PROGRESS   (Ephemeral: Pulse)
IN_PROGRESS (Pulse) ──[Foreman: Auditor PASS]────→ REVIEW        (Ephemeral: Pulse)
IN_PROGRESS (Pulse) ──[Governor: failure ≥ 3]────→ STUCK         (Ephemeral: Pulse)
REVIEW (Pulse) ──[Chief: PASS]───────────────────→ APPROVED      (Ephemeral: Pulse)
REVIEW (Pulse) ──[Chief: REWORK]─────────────────→ READY         (Ephemeral: Pulse)
APPROVED (Pulse) ──[forge merge]─────────────────→ COMPLETED     (Durable: Manifest)
STUCK (Pulse) ──[Governor HITL: Planner resolves]→ READY         (Ephemeral: Pulse)
Any (Manifest) ──[Governor HITL: Director/Planner]→ DEPRECATED    (Durable: Manifest)
```

---

## 4. Primary Entry Points (Governor-Led)

| Command | Persona | Goal | Interactive Dialogue |
| :--- | :--- | :--- | :--- |
| `forge vision` | ANALYST | Vision & Specifications | **YES** (Iterative) |
| `forge plan` | PLANNER | Blueprints & Tasks | **YES** (Iterative) |
| `forge work` | GOVERNOR | Execution & Promotion | NO (Production only) |
| `forge merge` | DIRECTOR | Integration | NO (Admin only) |

---

## 5. Automation & Durability

### 5.1 Automatic Promotion
The Governor loop automatically evaluates `PENDING` tasks. When all dependencies are marked `COMPLETED` in the manifest, the Governor promotes the task to `READY`.

### 5.2 Durable Integration
The `forge merge` command is the only bridge from Ephemeral Pulse to Durable Manifest. It integrates code and records the `COMPLETED` status in the manifest task ledger.

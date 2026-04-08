# Forge Industrial Workflow: Operational Design (v9)

This document is the definitive master manual for the Forge facility's loops and state transitions. The **Governor** is the singular active persona across all control commands, managing specialized agents and human interaction gates.

## 1. Primary Entry Points (Governor Orchestration)
The facility operates via three high-level loops. Each command manages exactly one active sub-agent at a time to ensure clear TTY coordination.

| Command | Governor Phase | Active Sub-Agent | Mode | Exit Condition |
| :--- | :--- | :--- | :--- | :--- |
| `forge vision` | **VISION** | **ANALYST** | Strategic | Director says `Y` OR `s`. |
| `forge plan` | **PLANNING** | **PLANNER** | Strategic | Director says `Y` OR `s`. |
| `forge work` | **PRODUCTION** | **FOREMAN** | Production | Task Approved (`Y`) OR Idle OR `s`. |

---

## 2. Phase 1: Strategic Vision (`forge vision`)
**Goal**: Transform architectural intent into a formal Specification (`Sxxxx.md`).

1.  **Entry**: Human launches `forge vision`. The **Governor** initiates the Vision Phase.
2.  **Scope Selection**: Governor spawns **ANALYST**. `ANALYST` presents the "Floor State" and asks the Director to select a target (Vision, existing Spec, or new Spec).
3.  **Interaction**: `ANALYST` inherits the Governor's TTY for interactive requirements elicitation.
4.  **Handoff**: `ANALYST` writes/updates the `Sxxxx.md` file, sets status to **PROPOSED** in the Registry, and **AUTONOMOUSLY EXITS** (Stand Down).
5.  **The Vision Gate (Governor Control)**: Governor reclaims the TTY and blocks:
    *   **Prompt**: `Approve this Specification? (Y/n/s):`
    *   **Case (Y) - Accept**: Spec transitions to **APPROVED**. **Governor Exits.**
    *   **Case (N) - Refine**: Governor prompts for feedback, records it, and **IMMEDIATELY RE-SPAWNS** `ANALYST`.
    *   **Case (S) - Stand Down**: **Governor Exits.** Spec state is preserved as **PROPOSED**.
6.  **Next Step**: Human launches `forge plan`.

---

## 3. Phase 2: Industrial Design (`forge plan`)
**Goal**: Transform a Specification into actionable Blueprints and Tasks.

1.  **Entry**: Human launches `forge plan`. The **Governor** initiates the Planning Phase.
2.  **Scope Selection**: Governor spawns **PLANNER**. `PLANNER` asks to decompose a new **APPROVED** Spec or revise an existing Blueprint.
3.  **Interaction**: `PLANNER` inherits the TTY for technical decomposition and Task mapping.
4.  **Handoff**: `PLANNER` writes the `Bxxxx.json` and `Txxx.json` files, sets Blueprint status to **PROPOSED**, and **AUTONOMOUSLY EXITS**.
5.  **The Planning Gate (Governor Control)**: Governor reclaims the TTY and blocks:
    *   **Prompt**: `Approve this Blueprint and Task List? (Y/n/s):`
    *   **Case (Y) - Accept**: Blueprint becomes **APPROVED**; tasks move to **PENDING**. **Governor Exits.**
    *   **Case (N) - Refine**: Governor prompts for feedback, records it, and **IMMEDIATELY RE-SPAWNS** `PLANNER`.
    *   **Case (S) - Stand Down**: **Governor Exits.** Blueprint state is preserved as **PROPOSED**.
6.  **Next Step**: Human launches `forge work`.

---

## 4. Phase 3: The Production Pulse (`forge work`)
**Goal**: Autonomous implementation and verification. Managed by the Governor.

### 4.1 The Pulse Cycle (Foreman Orchestration)
The Governor processes **APPROVED** tasks **sequentially** (computing the effective **READY** state based on blockers). For the active task, it spawns a **FOREMAN**:
1.  **Preparation**: FOREMAN synchronizes the workspace and establishes a pulse lease (Effective status: **IN_PROGRESS**).
2.  **Implementation Swarm**: FOREMAN sequentially spawns `SMITH` (TDD), `INSPECTOR` (Logic), and `AUDITOR` (Compliance).
3.  **Autonomous Rework**: If verification fails, FOREMAN re-spawns `SMITH` with findings. Max 3x before **STUCK**.
4.  **Review**: FOREMAN spawns `CHIEF` to compile the Review Package.
5.  **Hand-off**: `CHIEF` transitions task to **PROPOSED**. FOREMAN executes `facility_sync` and **EXITS**.

### 4.2 The Code Gate (Governor Control)
The Governor detects the **PROPOSED** task and blocks the loop:
*   **Prompt**: `Approve task <ID>? (Y/n/s):`
*   **Case (Y) - Approve**: Task transitions to **APPROVED**. **Governor Exits.** (Mandatory exit for manual `merge`).
*   **Case (N) - Rework**: Governor prompts for feedback, resets task to **APPROVED** (Ready for rework), and **IMMEDIATELY CONTINUES** the loop (dispatches a new FOREMAN).
*   **Case (S) - Stand Down**: **Governor Exits.** Task state is preserved as **PROPOSED**.

---

## 5. Crisis Management Loop (`STUCK / DEAD-LETTER`)
**Trigger**: Task observed as **STUCK** or **DEAD-LETTER** based on pulse data.

1.  **Escalation**: Governor identifies task as **STUCK** or **DEAD-LETTER**.
2.  **Crisis Session**: Governor initiates an interactive session, spawning **PLANNER**.
3.  **Interaction**: Director and `PLANNER` inherit the TTY to diagnose and re-architect.
4.  **Resolution**: `PLANNER` updates Registry, resets task to **APPROVED**, and **STANDS DOWN**.
5.  **Resumption**: Governor **IMMEDIATELY CONTINUES** the production loop.

---

## 6. Integration & Cleanup (`forge merge`)
**Goal**: Move approved code to the main repository and clean the floor.

1.  **Entry**: Human launches `forge merge`.
2.  **Integration**: Core CLI maintenance logic merges **APPROVED** branches into `main` in dependency order.
3.  **Archival & Pruning**: Core logic moves logs/pulse states to `forge/archives/` and deletes Git Worktrees.
4.  **Finality**: Task status transitions to **COMPLETED**.

---

## 7. Administrative & Auxiliary Commands
*   **`forge status`**: Reports real-time Registry state and prioritized production schedule.
*   **`forge sync`**: Synchronizes Markdown views (`Sxxxx.md`, `Bxxxx.md`) from the Registry JSON/TOON.
*   **`forge priority`**: Interactive interface to reorder the production schedule.
*   **`forge update`**: Synchronizes the project with the latest facility assets and protocols.

---

## Architectural Mandates
1.  **Governor Sovereignty**: Only the Governor interacts with the Director for status transitions.
2.  **Sequential Production**: In the interactive production loop, tasks MUST be processed one at a time to ensure gate integrity.
3.  **Explicit Handover**: Every agent transition involves a TTY handover back to the Governor.
4.  **Registry Finality**: No transient state shall survive a command exit; all progress MUST be in the Registry.

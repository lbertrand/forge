# S0013: INDUSTRIAL FLOW ORCHESTRATION (v2)

## 1. STATEMENT OF INTENT
- INTENT: Formalize the interaction between autonomous agents, the Facility Governor, and the Director (Human) to ensure continuous production while maintaining high-fidelity governance.
- SCOPE: Define the state machines for Specification, Planning, Production, and Crisis Management.
- GOAL: Establish a single, human-gated interactive flow as the exclusive operational paradigm.
- REFERENCE: See `forge/registry/specifications/S0013/workflow_design.md` for detailed step-by-step operational procedures.

## 2. DEPRECATION NOTICE
- Ubiquitous: The `--continuous` and `--max-pulses` flags for the `work` command SHALL be DEPRECATED.
- Ubiquitous: The Facility SHALL NOT support unsupervised autonomous transitions between task implementation and approval.

## 3. GOVERNOR SOVEREIGNTY
- Ubiquitous: The **Governor** SHALL be the singular active persona across all control commands (`vision`, `plan`, `work`).
- Ubiquitous: Only the **Governor** SHALL interact with the human Director for final status transitions and approval gates.
- Ubiquitous: Every sub-agent pulse SHALL conclude with a TTY handover back to the Governor.

## 4. PHASE 1: STRATEGIC VISION (`forge vision`)
**Goal:** Define architectural intent and requirements (Sxxxx).
**Interaction Mode:** STRATEGIC (Interactive TTY Dialogue).

| Current State | Sub-Agent | Transition Trigger | Next State | Gate |
| :--- | :--- | :--- | :--- | :--- |
| **DRAFT / MISSING** | Analyst | Vision Elicitation | **PROPOSED** | Stand Down |
| **PROPOSED** | Governor | Director Approval (Y) | **READY** | Governor HITL Gate |
| **PROPOSED** | Governor | Director Refinement (N) | **DRAFT** | Immediate Respawn |

---

## 5. PHASE 2: INDUSTRIAL DESIGN (`forge plan`)
**Goal:** Decompose Specification into Blueprints (Bxxxx) and Atomic Tasks (Txxx).
**Interaction Mode:** STRATEGIC (Interactive TTY Dialogue).

| Current State | Sub-Agent | Transition Trigger | Next State | Gate |
| :--- | :--- | :--- | :--- | :--- |
| **READY** | Planner | Downward Planning Pass | **PROPOSED** | Stand Down |
| **PROPOSED** | Governor | Director Approval (Y) | **APPROVED** | Governor HITL Gate |
| **PROPOSED** | Governor | Director Refinement (N) | **READY** | Immediate Respawn |

---

## 6. PHASE 3: PRODUCTION LOOP (`forge work`)
**Goal:** Implement and verify atomic tasks via TDD.
**Interaction Mode:** PRODUCTION (Background Swarm / Sequential Interactive Gate).

| Current State | Sub-Agent | Transition Trigger | Next State | Gate |
| :--- | :--- | :--- | :--- | :--- |
| **READY** | Foreman | Implementation Pulse | **IN_PROGRESS** | Automatic |
| **IN_PROGRESS** | Smith | TDD Cycle (R-G-R) | **IN_PROGRESS** | Automated |
| **IN_PROGRESS** | Auditor | Compliance Gate | **IN_PROGRESS** | Automated |
| **IN_PROGRESS** | Chief | Review Pkg Ready | **PROPOSED** | Stand Down |
| **PROPOSED** | Governor | Director Approval (Y) | **APPROVED** | Governor HITL Gate |
| **PROPOSED** | Governor | Director Refinement (N) | **READY** | Immediate Continuation |

### 6.1 Sequential Integrity
- Ubiquitous: The Governor SHALL process READY tasks sequentially in the interactive loop.
- Ubiquitous: The `work` command SHALL terminate upon any task reaching **APPROVED** status to allow for manual integration (`forge merge`).

---

## 7. PHASE 4: CRISIS MANAGEMENT (STUCK / DEAD-LETTER)
**Goal:** Resolve implementation blockers via architectural revision.
**Interaction Mode:** STRATEGIC (Interactive TTY Dialogue).

| Current State | Sub-Agent | Transition Trigger | Next State | Gate |
| :--- | :--- | :--- | :--- | :--- |
| **STUCK / DEAD-LETTER** | Governor | Crisis Detection | **READY** | Automatic |
| **READY** | Planner | Crisis Dialogue | **READY (NEW)** | Stand Down |

---

## 8. INTERACTIVE SESSION MANDATES (TTY)

### 8.1 Strategic Sub-Agents (Planner, Analyst)
- **Mandate:** SHALL NOT use the `-y` flag.
- **Mandate:** SHALL inherit the Governor's TTY for direct back-and-forth refinement.

### 8.2 Production Sub-Agents (Smith, Auditor, Inspector)
- **Mandate:** SHALL use the `-y` flag.
- **Mandate:** SHALL pipe all output to structured logs for the Chief's Review Package.

## 9. GOVERNOR APPROVAL GATE (HITL)
- **Trigger:** Any entity in **PROPOSED** status.
- **Action:** Present the `plan_summary` or `ReviewPackage` and wait for (Y/n/s).
- **Persistence:** Record the approval outcome and Director feedback in the Registry.

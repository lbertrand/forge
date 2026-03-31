# S0013: INDUSTRIAL FLOW ORCHESTRATION

## 1. STATEMENT OF INTENT
- INTENT: Formalize the interaction between autonomous agents, the Facility Governor, and the Director (Human) to ensure continuous production while maintaining high-fidelity governance.
- SCOPE: Define the state machines for Specification, Planning, Production, and Crisis Management.

## 2. PHASE 1: SPECIFICATION (THE ANALYST)
**Goal:** Define architectural intent and requirements (Sxxxx).
**Interaction Mode:** STRATEGIC (Interactive TTY Dialogue).

| Current State | Agent | Transition Trigger | Next State | Gate |
| :--- | :--- | :--- | :--- | :--- |
| **DRAFT / MISSING** | Analyst | Vision Elicitation / Dialogue | **PROPOSED** | Human Dialogue |
| **PROPOSED** | Governor | Director Approval (Y/n) | **READY** | Governor HITL Gate |
| **READY** | Planner | Baton passed for Blueprinting | **IN_PROGRESS** | Automatic |

---

## 3. PHASE 2: PLANNING (THE PLANNER)
**Goal:** Decompose Specification into Blueprints (Bxxxx) and Atomic Tasks (Txxx).
**Interaction Mode:** STRATEGIC (Interactive TTY Dialogue).

| Current State | Agent | Transition Trigger | Next State | Gate |
| :--- | :--- | :--- | :--- | :--- |
| **READY** | Planner | Downward Planning Pass / Dialogue | **PROPOSED** | Human Dialogue |
| **PROPOSED** | Governor | Director Approval (Y/n) | **READY** | Governor HITL Gate |
| **READY** | Foreman | Baton passed for Implementation | **IN_PROGRESS** | Automatic |

---

## 4. PHASE 3: PRODUCTION LOOP (THE SMITH & AUDITOR)
**Goal:** Implement and verify atomic tasks via TDD.
**Interaction Mode:** PRODUCTION (Background / Non-Interactive).

| Current State | Agent | Transition Trigger | Next State | Gate |
| :--- | :--- | :--- | :--- | :--- |
| **READY** | Foreman | Workspace Sync & TDD Prep | **IN_PROGRESS** | Automatic |
| **IN_PROGRESS** | Smith | RED-GREEN-REFACTOR Cycle | **IN_PROGRESS** | TDD (Test Suite) |
| **IN_PROGRESS** | Auditor | Purity, Coverage, & Style Gates | **REVIEW** | Automated Gates |
| **REVIEW** | Chief | Review Package Construction | **PROPOSED** | HITL Prep |
| **PROPOSED** | Governor | Director Approval (Y/n) | **APPROVED** | Governor HITL Gate |
| **APPROVED** | Director | forge merge | **COMPLETED** | Human Integration |

---

## 5. PHASE 4: CRISIS MANAGEMENT (STUCK / DEAD-LETTER)
**Goal:** Resolve implementation blockers via architectural revision.
**Interaction Mode:** STRATEGIC (Interactive TTY Dialogue).

| Current State | Agent | Transition Trigger | Next State | Gate |
| :--- | :--- | :--- | :--- | :--- |
| **STUCK / DEAD-LETTER** | Governor | Crisis Detection (3x Failure) | **READY** | Automatic |
| **READY** | Planner | Crisis Dialogue & Decomposition | **PROPOSED** | Human Dialogue |
| **PROPOSED** | Governor | Director Approval (Y/n) | **READY (NEW)** | Governor HITL Gate |

---

## 6. INTERACTIVE SESSION MANDATES (TTY)

### 6.1 Strategic Agents (Planner, Analyst)
- **Mandate:** SHALL NOT use the `-y` flag.
- **Mandate:** SHALL NOT pipe stdout/stderr to the Governor's log in a way that blocks TTY.
- **Goal:** Enable back-and-forth refinement of intent before work is committed to the Registry.

### 6.2 Production Agents (Smith, Auditor, Inspector)
- **Mandate:** SHALL use the `-y` flag.
- **Mandate:** SHALL pipe all output to structured logs for the Chief's Review Package.
- **Goal:** Uninterrupted, autonomous execution of well-defined plans.

## 7. GOVERNOR APPROVAL GATE (HITL)
- **Trigger:** Any task in **PROPOSED** status.
- **UI:** Present the `plan_summary` or `ReviewPackage` and wait for (Y/n).
- **Persistence:** Record the approval outcome in the Registry and the Pulse Audit Log.

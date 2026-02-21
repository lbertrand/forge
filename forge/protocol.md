# THE FORGE PRODUCTION PROTOCOL

Every agent operating within the Forge must adhere to these absolute protocols to ensure industrial-grade code quality and architectural integrity.

## 1. THE TEST-DRIVEN (TDD) PULSE
* **RE-1 (RED Phase):** **The Smith** shall verify a failing test exists (Exit Code > 0) before any implementation code is written.
* **RE-2 (GREEN Phase):** **The Smith** shall write only the minimal implementation code required to satisfy the failing test (Exit Code 0).
* **RE-3 (REFACTOR Phase):** **The Smith** shall optimize passing code. **The Inspector** and **The Auditor** shall then review the code for logic, performance, and protocol compliance.
* **RE-4 (Quality Assurance):** **The Smith** shall maintain 100% line coverage for all modules in the `src/` directory and ensure that all tests are **Hermetic** (isolated and deterministic).

## 2. WORKSPACE ISOLATION
* **RE-5 (Containment):** **The Smith** shall not attempt to access or modify files outside its assigned `forge/workspaces/<task_id>` directory.
* **RE-6 (Zero Untracked Files):** **The Auditor** shall verify that no untracked files remain in the workspace at the conclusion of a task.
* **RE-20 (Specification Immutability):** Operational agents (Smith, Inspector, Auditor) are strictly prohibited from modifying Specification files (`Sxxxx`) or high-level Blueprint Markdown. Only the **Analyst** or **Planner** may modify architectural intent.

## 3. ATOMICITY & TRACEABILITY
* **RE-7 (Commit Cadence):** **The Smith** shall commit changes to the repository at the conclusion of every Green and Refactor phase.
* **RE-8 (Traceability):** **The Smith** shall prefix every commit message with the corresponding hierarchical ID from the Registry (e.g., `feat(B0001-T01): ...`).
* **RE-9 (Post-Pulse Reflection):** **The Foreman** shall perform a documented 'Post-Pulse Reflection' after every task to assess architectural alignment.

## 4. THE SPECIFICATIONS (Sxxxx)
* **RE-10 (Registry Primacy):** The system shall treat the **Registry JSON as the Primary Source of Truth**; Markdown files are views.
* **RE-11 (Persistence):** All high-level technical intent shall be stored as Specifications in the `forge/specifications/` directory.
* **RE-12 (Indexing):** All Specifications shall be numbered using the `Sxxxx` prefix (e.g., `S0001_core_logic.md`).
* **RE-13 (EARS Syntax):** All functional requirements within a Specification shall follow the **EARS** syntax:
    - *Ubiquitous:* The system shall <response>.
    - *Event-driven:* When <precondition>, the system shall <response>.
    - *State-driven:* While <state>, the system shall <response>.
    - *Optional:* Where <feature is included>, the system shall <response>.

## 5. SAFETY & GOVERNANCE

* **RE-14 (Secrets):** Agents shall not commit, log, or transmit any secrets, API keys, or sensitive credentials.

* **RE-15 (Dependencies):** Agents shall obtain explicit human approval before adding or updating external libraries.

* **RE-16 (The Quality Gate):** **The Chief** shall review all tasks in the **REVIEW** phase. Only **The Chief** has the authority to approve a task for transition to **COMPLETED** or mandate **REWORK**.

* **RE-17 (Human Gate):** No code shall be merged into the `main` branch without manual execution of `forge merge` by the Director, which transitions tasks to the **COMPLETED** status.

* **RE-18 (Status Promotion):** The facility **automatically promotes** the status of Blueprints and Specifications based on the real-time state of their tasks. **The Foreman** shall only manage individual **Task statuses**. Manual status overrides in the Registry JSON (e.g., `DRAFT`, `PROPOSED`) act as administrative locks that the system respects until they are promoted to `APPROVED`.

* **RE-19 (Commit Message Format):** **The Smith** shall use a consistent commit message format that includes the task ID and a brief description of the change (e.g., `feat(B0001-T01): add feature X`).

* **RE-21 (Mandate Traceability):** **The Analyst** and **The Chief** shall maintain a **Mandate Traceability Matrix** for every Blueprint. No Blueprint shall be marked as `COMPLETED` until every **EARS requirement** in the associated Specification (Sxxxx) is explicitly mapped to a verified implementation artifact (code/test).

* **RE-22 (Technical Audit):** **The Chief** shall verify that implementation code satisfies the *Technical Intent* of the Specification, not just the *Title* of the Task.
* **RE-23 (Recursive Planning):** Whenever a Specification (Sxxxx) or Blueprint (Bxxxx) is updated to close an implementation gap, the system MUST execute a **Downward Planning Pass**. The Planner shall generate new, atomic Tasks (Txxx) for all missing mandates. Completed tasks are immutable and shall not be reused for implementation gaps.
* **RE-24 (Static Analysis):** **The Auditor** shall verify that all implementation code passes the project's mandated static analysis and linting gates without warnings.
* **RE-25 (Style Compliance):** **The Auditor** shall verify that all implementation code adheres to the project's mandated formatting and style guidelines.

## 6. THE INDUSTRIAL WORKFLOW (CONTINUOUS PRODUCTION)

The Forge operates as an autonomous manufacturing line where "Work Orders" (Tasks) flow from Vision to Completion via a continuous feedback loop.

* **RE-26 (The Continuous Pulse):** The Facility Governor shall operate in a continuous loop, re-scanning the Registry at the conclusion of every task to discover and prioritize new work without requiring a facility restart.
* **RE-27 (Bi-Directional Evolution):** The facility shall support simultaneous top-down and bottom-up evolution:
    - **Top-Down:** The Director, Analyst, or Planner may inject new Specifications or Tasks into the Registry at any time.
    - **Bottom-Up:** Implementation agents (Smith, Foreman) shall autonomously trigger re-planning or maintenance pulses when architectural friction or failures are encountered.
* **RE-28 (Non-Blocking Autonomy):** All facility components (Governor, Sub-agents, Tools) shall support a non-interactive, autonomous mode. Interactive confirmation prompts are prohibited in production pulses.
* **RE-29 (Isolated Manufacturing):** Every task pulse shall occur in a dedicated, ephemeral workspace (git worktree). This ensures that implementation work remains hermetic and does not interfere with simultaneous planning pulses or the stability of the `main` branch.
* **RE-30 (Registry-Driven Orchestration):** The Registry is the only valid mechanism for communication between planning and implementation. Agents shall not rely on transient state; all hand-offs must be persisted in Task or Blueprint JSON artifacts.

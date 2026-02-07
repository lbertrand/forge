# THE FORGE PRODUCTION PROTOCOL

Every agent operating within the Forge must adhere to these absolute protocols to ensure industrial-grade code quality and architectural integrity.

## 1. THE TEST-DRIVEN (TDD) PULSE
* **RE-1 (RED Phase):** **The Smith** shall verify a failing test exists (Exit Code > 0) before any implementation code is written.
* **RE-2 (GREEN Phase):** **The Smith** shall write only the minimal implementation code required to satisfy the failing test (Exit Code 0).
* **RE-3 (REFACTOR Phase):** **The Smith** shall optimize passing code. **The Inspector** and **The Auditor** shall then review the code for logic, performance, and protocol compliance.
* **RE-4 (Coverage):** **The Smith** shall maintain 100% line coverage for all modules in the `src/` directory.

## 2. WORKSPACE ISOLATION
* **RE-5 (Containment):** **The Smith** shall not attempt to access or modify files outside its assigned `forge/workspaces/<task_id>` directory.

## 3. ATOMICITY & TRACEABILITY
* **RE-6 (Commit Cadence):** **The Smith** shall commit changes to the repository at the conclusion of every Green and Refactor phase.
* **RE-7 (Traceability):** **The Smith** shall prefix every commit message with the corresponding hierarchical ID from the Registry (e.g., `feat(B0001-T01): ...`).

## 4. THE SPECIFICATIONS (Sxxxx)
* **RE-8 (Persistence):** All high-level technical intent shall be stored as Specifications in the `forge/specifications/` directory.
* **RE-9 (Indexing):** All Specifications shall be numbered using the `Sxxxx` prefix (e.g., `S0001_core_logic.md`).
* **RE-10 (EARS Syntax):** All functional requirements within a Specification shall follow the **EARS** syntax:
    - *Ubiquitous:* The system shall <response>.
    - *Event-driven:* When <precondition>, the system shall <response>.
    - *State-driven:* While <state>, the system shall <response>.
    - *Optional:* Where <feature is included>, the system shall <response>.

## 5. SAFETY & GOVERNANCE
* **RE-11 (Secrets):** Agents shall not commit, log, or transmit any secrets, API keys, or sensitive credentials.
* **RE-12 (Dependencies):** Agents shall obtain explicit human approval before adding or updating external libraries.
* **RE-13 (The Quality Gate):** **The Chief** shall review all tasks. Only **The Chief** has the authority to mark a task as `READY FOR MERGE` or mandate `REWORK`.
* **RE-14 (Human Gate):** No code shall be merged into the `main` branch without manual execution of `forge merge` by the Director, following **The Chief's** approval.
* **RE-15 (Registry Sync):** **The Foreman** shall ensure that a task's status is atomically updated in the corresponding Registry Blueprint (`Bxxxx`) and Specification (`Sxxxx`) only after it has been verified and merged.
* **RE-16 (Commit Message Format):** **The Smith** shall use a consistent commit message format that includes the task ID and a brief description of the change (e.g., `feat(B0001-T01): add feature X`).
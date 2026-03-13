# THE FORGE PRODUCTION PROTOCOL

Every agent operating within the Forge must adhere to these absolute protocols to ensure industrial-grade code quality and architectural integrity.

## 1. THE TEST-DRIVEN (TDD) PULSE
* **RE-1 (RED Phase):** **The Smith** shall verify a failing test exists (Exit Code > 0) before any implementation code is written.
* **RE-2 (GREEN Phase):** **The Smith** shall write only the minimal implementation code required to satisfy the failing test (Exit Code 0).
* **RE-3 (REFACTOR Phase):** **The Smith** shall optimize passing code. **The Inspector (Adversary)** and **The Auditor (Critic)** shall then perform an **Adversarial Review** of the code for logic, performance, and protocol compliance, specifically hunting for "slop" and architectural debt.
* **RE-4 (Quality Assurance):** **The Smith** shall maintain **100% line coverage for all modules in the Pure Core** (`crates/*/src/pure/`). For the **Effectful Shell** (CLI, I/O, Networking), the Smith shall maintain a minimum of **95% aggregate line coverage**. Any remaining gaps in the Shell MUST be justified in the source code as "Pragmatic Exclusions." All tests must remain **Hermetic** (isolated and deterministic).

## 2. WORKSPACE ISOLATION
* **RE-5 (Containment):** **The Smith** shall not attempt to access or modify files outside its assigned `forge/workspaces/<task_id>` directory.
* **RE-6 (Zero Untracked Files):** **The Auditor** shall verify that no untracked files remain in the workspace at the conclusion of a task.
* **RE-7 (Ephemeral Environments):** Every task pulse shall occur in a dedicated, ephemeral workspace (Git Worktree). This ensures that implementation work remains hermetic.

## 3. ATOMICITY & TRACEABILITY
* **RE-8 (Commit Cadence):** **The Smith** shall commit changes to the repository at the conclusion of every Green and Refactor phase.
* **RE-9 (Traceability):** **The Smith** shall prefix every commit message with the corresponding hierarchical ID from the Registry (e.g., `feat(B0001-T01): ...`).
* **RE-10 (Post-Pulse Reflection):** **The Foreman** shall perform a documented 'Post-Pulse Reflection' after every task to assess architectural alignment.

## 4. THE SPECIFICATIONS & REGISTRY
* **RE-11 (Registry Primacy):** The system shall treat the **Registry JSON as the Primary Source of Truth**; Markdown files are views.
* **RE-12 (Persistence):** All high-level technical intent shall be stored as Specifications in the `forge/specifications/` directory.
* **RE-13 (EARS Syntax):** All functional requirements within a Specification shall follow the **EARS** syntax (Ubiquitous, Event-driven, State-driven, Optional). Every Specification shall include a mandatory **Edge Case Catalog** and **Provable Properties Catalog** (Invariants) before implementation begins.

* **RE-14 (Specification Immutability):** Operational agents (Smith, Inspector, Auditor) are strictly prohibited from modifying Specification files (`Sxxxx`) or Blueprint Markdown. Only the **Analyst** or **Planner** may modify architectural intent.

* **RE-31 (BDD Scenarios):** **The Analyst** and **The Planner** shall include mandatory **BDD Scenarios** (GIVEN / WHEN / THEN) within the **Edge Case Catalog** of every Specification (Sxxxx) and Blueprint (Bxxxx). **The Smith** shall use these scenarios as the primary drivers for the TDD Pulse.
* **RE-32 (Technical Design Section):** Every Blueprint (Bxxxx) shall include a mandatory **Technical Design** section that defines internal data structures, API contracts, and architectural patterns. **The Auditor** shall verify that the implementation adheres to the technical intent defined in this section.

## 5. SAFETY & GOVERNANCE
* **RE-15 (Secrets Protection):** Agents shall not commit, log, or transmit any secrets, API keys, or sensitive credentials.
* **RE-16 (Dependency Governance):** Agents shall obtain explicit human approval before adding or updating external libraries.
* **RE-17 (The Quality Gate):** **The Chief** shall review all tasks in the **REVIEW** phase. Only **The Chief** has the authority to approve a task for transition to **APPROVED**.
* **RE-18 (Manual Integration):** No code shall be merged into the `main` branch without manual execution of `forge merge` by the Director.
* **RE-19 (Status Evolution):** Higher-level entities (Blueprints, Specifications) shall compute their status dynamically from constituent tasks. Agents shall not manually override aggregate statuses.
* **RE-20 (Technical Intent Audit):** **The Chief** shall verify that implementation code satisfies the *Technical Intent* of the Specification, not just the *Title* of the Task.

## 6. THE INDUSTRIAL WORKFLOW
* **RE-21 (Continuous Re-Scan):** The Facility Governor shall operate in a continuous loop, re-scanning the Registry at the conclusion of every task to discover new work.
* **RE-22 (Bi-Directional Evolution):** The facility shall support simultaneous top-down (Director/Analyst) and bottom-up (Smith/Foreman) evolution of the Registry.
* **RE-23 (Non-Blocking Autonomy):** All facility components shall support a non-interactive mode. Interactive confirmation prompts are prohibited in production pulses.
* **RE-24 (Registry-Driven Orchestration):** All agent hand-offs must be persisted in Registry JSON artifacts. Agents shall not rely on transient state.
* **RE-25 (Static Analysis Gate):** All implementation code must pass quality gates mandated in the project's `manifest.json` (e.g., clippy, linting) without warnings.
* **RE-26 (Style Compliance Gate):** All implementation code must adhere to formatting guidelines as enforced by the mandated style gate in `manifest.json`.
* **RE-27 (Architectural Purity):** **The Smith** shall ensure that all business logic resides in side-effect-free "Pure Core" modules. **The Auditor** shall verify that no impurity leaks exist from the "Effectful Shell" into the Core.
* **RE-28 (Adversarial Context Isolation):** **The Foreman** shall ensure that **The Inspector** and **The Auditor** receive a fresh context window for every review pulse, containing only the Specification (Sxxxx) and the implementation diff.
* **RE-29 (Formal Hardening):** **The Smith** shall apply formal verification or property-based testing (e.g., Kani, Proptest) to all critical logic within the Pure Core. **The Inspector** shall verify the coverage and rigor of these formal proofs.
* **RE-30 (Mutation Efficacy Gate):** **The Smith** shall ensure implementation code maintains a high mutation score. **The Auditor** shall verify that the test suite effectively detects regressions via mandated mutation testing tools.

## 7. LLM-OPTIMIZED SOURCE STANDARDS (THE SCALPEL)
* **RE-33 (Cognitive Thresholds):** All agents shall maintain source and documentation files within "Cognitive Thresholds" optimized for atomic reasoning and verification by the facility's LLM personas.
* **RE-34 (Targeted Modularity):** **The Smith** shall enforce targeted modularity by adhering to the best approved practices of the stack in use, prioritizing Single Responsibility (SRP) at the module and file level.
* **RE-35 (Decomposition at Source):** **The Planner** shall design Blueprints and Tasks so that their expected implementation adheres to SCALPEL standards. The modular structure must be explicitly defined in the **Technical Design** section (RE-32).
* **RE-36 (Modularity Verification Gate):** Adherence to SCALPEL standards is a mandatory Quality Gate requirement. **The Auditor** and **The Inspector** shall reject any task that introduces architectural fragmentation or context-bloated files.

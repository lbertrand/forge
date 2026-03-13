# S0000: PRODUCT VISION
Status: APPROVED

## 1. STATEMENT OF INTENT
**Forge** is a terminal-native, hierarchical multi-agent framework designed to transform Large Language Models into a disciplined, industrial-grade software agency. While Forge is initially used to build itself, it is designed as a **general-purpose software manufacturing facility** capable of developing applications across any technology stack (Rust, TypeScript, Python, etc.) and architecture (CLI, Web, UI). By enforcing absolute adherence to **Specification-Driven Development (SDD)** and **Test-Driven Development (TDD)**, Forge ensures architectural integrity and 100% test coverage through a decentralized swarm of specialized agents.

## 2. TARGET AUDIENCE
* **The Director:** Human software architects who require high-assurance code generation.
* **Autonomous Agencies:** Systems designed to build and maintain software with minimal human intervention.
* **Product Developers:** Teams building complex, cross-platform applications (including UI/UX heavy products).

## 3. CORE VALUES & FEATURES

### 3.1 Architectural Integrity (SDD)
* Ubiquitous: The system shall require a numbered technical specification (Sxxxx) for every feature.
* Ubiquitous: The system shall use EARS syntax for all functional requirements.
* Ubiquitous: The system shall include a mandatory **Edge Case Catalog** and a **Provable Properties Catalog** (Invariants) in every Specification (Sxxxx) before implementation begins.
* Ubiquitous: The system shall maintain a Hierarchical Registry where the project is decomposed into Blueprints (Bxxxx), and each Blueprint is further decomposed into atomic Tasks (Txxx).
* Ubiquitous: The system shall treat the Registry JSON as the Primary Source of Truth for all state and configuration, with Markdown Specifications acting as human-readable views.
* Ubiquitous: The system shall support the definition of generic technology stacks as specified in the Product Vision (S0000) of the target project.
* Ubiquitous: The system shall implement an **Append-Only Specification Protocol** where all architectural changes are tracked via new sequential specifications to preserve perfect historical traceability.
* Ubiquitous: The system shall mandate the use of **BDD-style Scenarios** to bridge the gap between high-level requirements and executable tests.

### 3.2 Industrial Quality (TDD)
* Ubiquitous: The system shall enforce a strict Red-Green-Refactor pulse.
* Ubiquitous: The system shall prohibit implementation code from being written until a failing test is established.
* Ubiquitous: The system shall maintain 100% line coverage for all implementation modules.
* Ubiquitous: The system shall mandate Hermetic Testing, ensuring all tests are isolated from the host environment and produce deterministic results without side effects or leaks.
* Ubiquitous: The system shall mandate an **Adversarial Review** phase for all implementation work, where the reviewing agent (Auditor/Inspector) acts as a hyper-critical adversary to identify "slop" and architectural debt.
* Ubiquitous: The system shall enforce a **Fresh Context Mandate**, providing the Adversarial Reviewer with a clean context window containing only the Specification, Blueprints, and final code diff to ensure objective verification.

### 3.3 Clean Room Isolation
* Ubiquitous: The system shall isolate every task within a unique Git Worktree.
* Ubiquitous: The system shall prevent agents from accessing files outside their assigned workspace.
* Ubiquitous: The system shall enforce a Zero Untracked Files policy, requiring that all artifacts generated during a pulse are either committed, deleted, or explicitly ignored.

### 3.4 Interface Agnosticism
* Ubiquitous: The system shall support both CLI and UI-based interactions (e.g., Gemini UI).
* Ubiquitous: The system shall provide a consistent API for orchestration that allows for different frontend implementations.

### 3.5 Phase Transitions & Orchestration (The Governor)
* Ubiquitous: The system shall implement a Facility Governor—a persistent orchestration loop that manages the facility's autonomous operation.
* Ubiquitous: The system shall implement the full orchestration command suite (`init`, `update`, `vision`, `plan`, `work`, `status`, `review`, `merge`) as top-level CLI subcommands to interact with the Governor and trigger high-level phase transitions.
* Ubiquitous: The system shall implement Facility Evolution, allowing existing project workspaces to be synchronized with updated facility code (specs, protocols) while preserving project-specific configurations.
* Event-driven: When the Director issues the 'init' command, the system shall bootstrap the directory structure, Registry, and local Specs.
* Event-driven: When the Director issues the 'vision' command, the system shall initiate the Vision Phase (spawning the Analyst).
* Event-driven: When the Director issues the 'plan' command, the system shall transition from the Vision Phase to the Planning Phase (spawning the Planner).
* Event-driven: When the Director issues the 'work' command, the system shall activate the Facility Governor to autonomously manage the Implementation Phase.
* State-driven: While the Facility Governor is active, the system shall:
    * Continuously monitor the Registry for `PENDING` tasks whose dependencies are satisfied.
    * Autonomously spawn and manage isolated **Foreman** instances for all "Ready" tasks in parallel, up to a configurable concurrency limit.
    * Handle Foreman lifecycle events (completion, failure, escalation).
* Event-driven: When the Director issues the 'status' command, the system shall report the current phase, the real-time state of the Registry, and the status of the Governor's active workers.
* Event-driven: When the Director issues the 'review' command, the system shall initiate the Quality Gate phase (spawning the Chief).
* Event-driven: When the Director issues the 'merge' command, the system shall integrate approved tasks into the main branch and prune workspaces.

### 3.6 Hierarchical Orchestration (The Team)
* Ubiquitous: The system shall use a Facility Governor (The Brain) to maintain the high-level facility state and manage the swarm of operational agents.
* Ubiquitous: The system shall use a Foreman (Orchestrator) to manage individual task lifecycles and delegate work to sub-agents. The Foreman shall perform a 'Post-Pulse Reflection' at the conclusion of every task.
* Ubiquitous: The system shall use a Smith (Builder) to execute the TDD pulse (Red-Green-Refactor).
* Ubiquitous: The system shall use an **Inspector (Adversary)** to validate functional correctness and logic against specifications. The Inspector shall be incentivized to identify ambiguities and edge cases.
* Ubiquitous: The system shall use an **Auditor (Critic)** to enforce protocol compliance, security standards, and performance metrics. The Auditor shall strictly enforce the 'Zero Untracked Files' policy and the 'Fresh Context Mandate' during review.
* Ubiquitous: The system shall use a Chief (Lead Engineer) to facilitate the Quality Gate and present a consolidated Review Package containing Git Diffs, Test Execution Logs, and Auditor Compliance Reports to the Director for final approval.
* Event-driven: When the Governor begins a new task pulse, the system shall provision or resume a dedicated workspace (Git worktree) and a specialized MCP session for the active agent role.

### 3.7 The Delegation Contract
* Ubiquitous: The system shall enforce Tool Restriction, granting agents only the specific tools defined in their role's spec.
* Ubiquitous: The system shall implement Context Inheritance, where specialized agents receive a strict subset of the project context (the "Contract") required for their specific task role (e.g. Inspector receiving only the Specification and Diff).
* Event-driven: When the Governor dispatches an agent for a task pulse, the system shall automatically inject the target Task ID, assigned role, and Workspace Path into the agent's primary environment.

### 3.8 Facility Lifecycle & Status Vocabulary
Ubiquitous: The system shall enforce a standardized vocabulary for state across all hierarchical levels.

#### 3.8.1 Task Statuses (Txxx)
*   **PENDING:** The task is defined, but its dependencies (upstream tasks) are not yet COMPLETED.
*   **READY:** All dependencies are satisfied; the task is available for assignment to an agent.
*   **IN_PROGRESS:** An agent is actively working on the task within an isolated workspace.
*   **REVIEW:** Implementation is complete; the task is awaiting the Quality Gate (The Chief).
*   **COMPLETED:** The task has passed the Quality Gate, been merged into the main branch, and is now immutable.
*   **STUCK:** The task has failed the TDD pulse three times and requires Planner intervention.
*   **DEAD-LETTER:** The task is determined to be logically impossible and requires a Blueprint revision.

#### 3.8.2 Specification (Sxxxx) & Blueprint (Bxxxx) Statuses
*   **DRAFT:** The entity is currently being authored or revised.
*   **PROPOSED:** The entity is complete and awaiting Director approval.
*   **APPROVED:** The architecture is frozen and ready for implementation.
*   **IMPLEMENTATION:** Work is active on one or more constituent tasks.
*   **VERIFIED:** All constituent tasks are COMPLETED and validated.
*   **DEPRECATED:** The entity has been superseded or retired.

#### 3.8.3 Project Phases (Facility State)
*   **BOOTSTRAPPING:** Initial facility setup and environment verification.
*   **VISION:** The Analyst is active, defining product goals and high-level specifications.
*   **PLANNING:** The Planner is active, decomposing specifications into Blueprints and Tasks.
*   **IMPLEMENTATION:** The Governor is active, managing the autonomous execution of tasks.
*   **REVIEW:** The Chief is active, facilitating the Quality Gate for completed work.
*   **STABILIZATION:** Final audits, documentation hardening, and performance tuning.
*   **IDLE:** No active orchestration phases are running.

### 3.9 Architectural Purity (The Core & Shell)
* Ubiquitous: The system shall enforce a strict boundary between the **Pure Core** and the **Effectful Shell**.
* Ubiquitous: The system shall ensure that all business logic and domain rules reside within the Pure Core, ensuring they are deterministic, side-effect-free, and mathematically verifiable.
* Ubiquitous: The system shall isolate all side effects (I/O, database access, network calls, state updates) within the Effectful Shell, wrapping the Pure Core.
* Ubiquitous: The system shall prohibit the Pure Core from importing or directly calling modules within the Effectful Shell to prevent impurity leaks.

## 4. TECHNICAL CORE
* **Orchestration Language:** **Rust** (The Forge framework itself is built as a multi-crate workspace: `forge-core`, `forge-cli`, `the-furnace-mcp`).
* Ubiquitous: **Target Support:** The system shall support multi-language code generation (The agents shall be capable of writing code in any language mandated by a project's Vision).
* **Platform:** Cross-platform Terminal Interface and Web/GUI support (Gemini UI).
* **Foundation:** Built atop **Gemini AI Agent** and **Model Context Protocol (MCP)**.
* Ubiquitous: The system shall explicitly define its **Facility Technology Stack**, including the required compiler versions, package managers, and supporting binaries (e.g., `rustc`, `cargo`, `git`).
* Ubiquitous: Transport Flexibility: The system shall support both stdio and SSE over HTTP transport protocols for the MCP interface. stdio is prioritized for the initial bootstrapping phase to ensure immediate compatibility with the host environment.
* **State Management:** **Registry JSON is the Primary Source of Truth** (Markdown Specifications are generated views). Hierarchical Parent-Child relationship (Manifest -> Blueprints -> Tasks).
* **Testing Architecture:** **Hermetic Environment** (No host leaks, deterministic execution, containerized or sandboxed where possible).
* Ubiquitous: The system shall mandate **Formal Verification** (e.g., Kani) or **Property-Based Testing** (e.g., Proptest) for all critical business logic within the Pure Core to ensure mathematical correctness.
* Ubiquitous: Spec Portability: The system shall support project-local agent specs stored within the `forge/assets/agents/` directory.
* Ubiquitous: **Spec Embedding:** The system shall embed all core Specs (Analyst, Planner, Foreman, Smith, etc.) within the `forge` binary to ensure the facility is self-contained and portable.
* Ubiquitous: **Protocol Enforcer:** The `forge-core` crate shall include an automated "Protocol Validator" that the system uses to check commit history and test logs for adherence to the TDD Pulse (RE-1 to RE-4).
* Ubiquitous: Config Resolution: The system shall resolve configuration via a strict hierarchy: Environment Variables > Project `config.json` > Global `config.json` > System Defaults.
* Ubiquitous: Bootstrapping Path: The system shall progress through three maturity phases:
    1. **The Furnace:** Minimum viable infrastructure (CLI/MCP).
    2. **The First Pour:** Autonomous build-out of core specs.
    3. **The Masterpiece:** Delivery of a Unified Forge Binary.

## 5. SUCCESS CRITERIA
* Ubiquitous: **Protocol Adherence:** 0% of merged code shall violate the TDD pulse or coverage requirements.
* Ubiquitous: **Atomic Pulse:** 100% of implementation commits shall contain exactly one passing test and its minimal implementation.
* Ubiquitous: **Mutation Score:** The system shall maintain a high **Mutation Score** (e.g., 90%+) for all critical business logic, ensuring that tests are effective at catching regressions.
* Ubiquitous: **Development Velocity:** The system shall monitor average "Time-to-Commit" for a single TDD pulse (Red-Green) to ensure rapid, atomic iterations.
* Ubiquitous: **Performance:** Task orchestration overhead (Worktree creation/Registry updates) shall remain under 2 seconds.
* Ubiquitous: **Reliability:** The system shall provide 100% traceability from a commit back to its originating EARS requirement.
* Ubiquitous: **UI Parity:** The system shall maintain full functional parity between the CLI and the Gemini UI for all orchestration commands.
* Ubiquitous: **Portability:** The system shall ensure a single, standalone binary is capable of initializing a new Forge facility and passing 100% of its own infrastructure tests.

## 6. CONSTRAINTS & BOUNDARIES
* Ubiquitous: Safety: The system shall never commit or transmit secrets, API keys, or PII.
* Ubiquitous: Governance: When a task involves new external dependencies, the system shall include the dependency justification in the Blueprint for Director review during the planning or review phase.
* Ubiquitous: Recovery: If a task fails the TDD pulse three times, the system shall escalate the task to 'STUCK' status and initiate a Crisis Dialogue with the Planner to evaluate technical blockers.
* Ubiquitous: Logic Gate: If a task is determined to be logically impossible under current constraints, the system shall move the task to 'DEAD-LETTER' status and mandate a Blueprint Revision by the Planner before any further attempts.
* Ubiquitous: Recursive Feedback: When a task is marked as STUCK or DEAD-LETTER, the system shall provide a mechanism to escalate the task back to the Planning Phase for architectural reassessment.
* Ubiquitous: Integrity: While an agent is active in a workspace, the system shall prohibit any manual file modifications within that workspace's directory to prevent state drift.
* Ubiquitous: Cleanliness: The system shall fail any task that results in untracked files within the workspace (Zero Untracked Files policy).
* Ubiquitous: Source of Truth: The system shall ensure that the Registry JSON remains the definitive record of project state; Markdown views shall be synchronized to the JSON, not vice versa.
* Ubiquitous: Atomic Sync: The system shall update a task's status in the Registry and Specifications only after the associated code has been successfully merged.
* Ubiquitous: **Traceability:** The system shall ensure every commit is prefixed with its hierarchical Registry ID (e.g., `feat(B0001-T01): ...`).

## 7. NON-GOALS
* **General Purpose Chat:** Forge is not a chatbot; it is a software manufacturing facility.
* Ubiquitous: **Direct Main Access:** The system shall ensure no agent ever has write access to the `main` branch.

## 8. OPERATIONAL WORKFLOW (THE CIRCULAR LIFECYCLE)

The Forge operates as a circular factory where architectural intent is decomposed, implemented, verified, and integrated through a series of specialized hand-offs.

### 8.1 The Five-Phase Lifecycle

| Phase | Primary Agent | Trigger | Output | Director Involvement |
| :--- | :--- | :--- | :--- | :--- |
| **1. Vision** | **Analyst** | `vision` | **Sxxxx** (Spec) | **Point 1:** Approval of Spec. |
| **2. Planning** | **Planner** | Analyst Sync | **Bxxxx** (Blueprint) | **Point 2:** Optional review. |
| **3. Execution** | **Governor** | Planner Approval | **Verified Worktree** | **Monitoring:** `forge status`. |
| **4. Quality Gate** | **Chief** | Verification | **Review Package** | **Point 3:** Approval of Review Package. |
| **5. Integration** | **Merge Engine** | Chief Approval | **Integrated main** | **Point 4:** Trigger `merge`. |

### 8.2 The Feedback Loops

The facility maintains three distinct loops to ensure stability and continuous improvement:

1.  **The Inner Loop (The TDD Pulse):**
    *   *Agent:* **The Smith**.
    *   *Mechanism:* Red (Fail) -> Green (Pass) -> Refactor.
    *   *Exit:* Atomic commit per phase.

2.  **The Middle Loop (Quality Enforcement):**
    *   *Agents:* **Foreman + Inspector + Auditor**.
    *   *Mechanism:* Post-pulse verification of logic and protocol.
    *   *Correction:* If logic fails or coverage drops, the Foreman mandates **REWORK** back to the Smith.

3.  **The Outer Loop (Recursive Improvement):**
    *   *Agents:* **Foreman + Analyst + Planner**.
    *   *Mechanism:* The **Post-Pulse Reflection** identifies operational friction (e.g., "this spec is too vague").
    *   *Correction:* The Analyst and Planner update the facility's own specifications and specs in the next cycle.

### 8.3 The Hand-off Protocol

*   **Contractual Delegation:** No agent is "told what to do" vaguely. Every hand-off is a **Contract** consisting of:
    1.  The specific **Task ID**.
    2.  The **Isolated Workspace** path.
    3.  The **EARS Requirements** from the Specification.
    4.  The **Spec Version** to ensure tool compliance.

### 8.4 Autonomous Delegation & Phase Transitions (The Chain of Command)

To minimize operational friction, the Forge implements a "Handoff Chain" where agents possess the authority to trigger subsequent phases via specialized facility tools:

1.  **Analyst Authority:** Ubiquitous: The system shall allow the Analyst to invoke `facility_set_phase(PLANNING)` to autonomously spawn the **Planner** upon Director approval of a Specification (`Sxxxx`).
2.  **Planner Authority:** Ubiquitous: The system shall allow the Planner to invoke `facility_set_phase(IMPLEMENTATION)` and `facility_trigger_work()` to activate the **Governor** upon Director approval of a Blueprint (`Bxxxx`) or completion of task decomposition.
3.  **Governor Authority:** Ubiquitous: The system shall grant the Governor the sole authority to spawn **Foremen** for all `READY` tasks.
4.  **Foreman Authority:** Ubiquitous: The system shall allow the Foreman to spawn the **Chief** for the Quality Gate upon successful verification of implementation work.
5.  **Chief Authority:** Ubiquitous: The system shall allow the Chief to authorize the final transition to the **Integration Phase** upon Director approval of the Review Package.

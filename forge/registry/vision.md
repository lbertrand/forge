# PRODUCT VISION

## 1. STATEMENT OF INTENT
### 1.1 The Problem
Large Language Models lack discipline, predictability, and safety when working on complex projects, leading to broken builds, uncontrolled edits, code drift, and general reasoning failures due to a lack of industrial rigor.

### 1.2 The Solution
Transform Large Language Models into a disciplined, industrial-grade software manufacturing facility (The Forge) operating via Specification-Driven Development (SDD) and Test-Driven Development (TDD) via a swarm of specialized agents executing on a native, zero-dependency engine (The Anvil).

## 2. TARGET AUDIENCE
- The Director: Human software architects requiring high-assurance code generation.
- Autonomous Agencies: Systems designed to build and maintain software with minimal human intervention.
- Product Developers: Teams building complex, cross-platform applications.

## 3. CORE VALUES & FEATURES

### 3.1 Architectural Integrity (SDD)
- Ubiquitous: The system shall require a numbered technical specification (Sxxxx) for every feature.
- Ubiquitous: The system shall use EARS syntax for all functional requirements.
- Ubiquitous: The system shall include a mandatory Edge Case Catalog and Provable Properties Catalog (Invariants) in every Specification.
- Ubiquitous: The system shall maintain a Hierarchical Registry where the project is decomposed into Blueprints (Bxxxx) and atomic Tasks (Txxx).
- Ubiquitous: The system shall treat the Registry JSON as the Primary Source of Truth for all state; Markdown Specifications act as generated views.
- Ubiquitous: The system shall support generic technology stacks as specified in the target project's Product Vision.
- Ubiquitous: The system shall implement an Append-Only Specification Protocol to preserve perfect historical traceability for all architectural changes.
- Ubiquitous: The system shall mandate the use of BDD-style Scenarios (GIVEN/WHEN/THEN) to bridge high-level requirements and executable tests.

### 3.2 Industrial Quality (TDD)
- Ubiquitous: The system shall enforce a strict Red-Green-Refactor pulse.
- Ubiquitous: The system shall prohibit implementation code from being written until a failing test is established.
- Ubiquitous: The system shall maintain 100% line coverage for all Pure Core modules and >=95% aggregate coverage for the Effectful Shell.
- Ubiquitous: The system shall mandate Hermetic Testing (isolated, deterministic tests without host leaks).
- Ubiquitous: The system shall mandate an Adversarial Review phase (Auditor/Inspector) acting as a hyper-critical adversary to identify architectural debt.
- Ubiquitous: The system shall enforce a Fresh Context Mandate for reviewers, providing only the Specification, Blueprints, and code diff.
- Ubiquitous: The system shall mandate formal verification (e.g., Kani) or property-based testing for all critical logic.

### 3.3 Clean Room Isolation
- Ubiquitous: The system shall isolate every task within a unique Git Worktree.
- Ubiquitous: The system shall enforce strict process boundaries, preventing agents from escaping the workspace or accessing system secrets.
- Ubiquitous: The system shall enforce a Zero Untracked Files policy for all task pulses.

### 3.4 Terminal-Native Experience
- Ubiquitous: The system shall be operated exclusively via a cross-platform Command Line Interface (CLI).
- Ubiquitous: The system shall provide a consistent internal API for orchestration to support headless automation.

### 3.5 Phase Transitions & Orchestration (The Governor)
- Ubiquitous: The system shall implement a Facility Governor (persistent orchestration loop) to manage autonomous operation.
- Ubiquitous: The system shall implement the orchestration command suite (init, update, vision, plan, work, status, review) as top-level CLI subcommands.
- Ubiquitous: The system shall implement Facility Evolution to synchronize project workspaces with updated facility code without breaking configurations.
- Event-driven: When the Director issues init, the system shall bootstrap the directory structure and Registry.
- Event-driven: When the Director issues vision, the system shall spawn the Analyst for the Vision Phase.
- Event-driven: When the Director issues plan, the system shall spawn the Planner for the Planning Phase.
- Event-driven: When the Director issues work, the system shall activate the Facility Governor.
- State-driven: While the Facility Governor is active, the system shall continuously monitor the Registry for READY tasks and prompt the Director to spawn isolated Foreman instances.
- Event-driven: When the Director issues status, the system shall report the current phase, Registry state, and active workers.
- Event-driven: When the Director issues review, the system shall spawn the Chief for the Quality Gate phase.
- Event-driven: When a task transitions to APPROVED, the system shall spawn the Integrator to autonomously integrate approved tasks and prune workspaces.

### 3.6 Hierarchical Orchestration (The Swarm)
- Ubiquitous: The system shall use an Analyst (Visionary) to elicit EARS requirements and BDD scenarios.
- Ubiquitous: The system shall use a Planner (Architect) to decompose specifications into Blueprints and atomic Tasks.
- Ubiquitous: The system shall use a Governor (The Brain) to maintain the high-level facility loop and dispatch tasks.
- Ubiquitous: The system shall use a Foreman (Orchestrator) to manage individual task lifecycles, coordinate sub-agents, and perform Post-Pulse Reflection.
- Ubiquitous: The system shall use a Smith (Builder) to execute the TDD pulse (Red-Green-Refactor).
- Ubiquitous: The system shall use an Inspector (Adversary) to validate functional correctness and logic.
- Ubiquitous: The system shall use an Auditor (Critic) to enforce protocol compliance, coverage thresholds, and purity.
- Ubiquitous: The system shall use a Chief (Lead Engineer) to compile the Review Package and await human approval.
- Ubiquitous: The system shall use an Integrator to autonomously merge APPROVED tasks into the main branch, resolve conflicts, and verify the global test suite.
- Ubiquitous: The system shall use a Janitor to autonomously prune stale workspaces and manage audit logs.
- Ubiquitous: The system shall use an Overseer to monitor the Live Unified Stream for systemic failures or process friction.
- Ubiquitous: The system shall use a Toolsmith to autonomously write, compile, and register new Rust MCP tools.

### 3.7 The Delegation Contract
- Ubiquitous: The system shall enforce Tool Restriction, granting agents only the specific tools defined in their role's spec.
- Ubiquitous: The system shall implement Context Inheritance, injecting only the necessary Task ID, assigned role, and Workspace Path into the agent's environment.

### 3.8 Facility Lifecycle & Status Vocabulary
- Ubiquitous: The system shall enforce a standardized vocabulary for state across all hierarchical levels.

#### 3.8.1 Task Statuses (Txxx)
- PENDING: Defined, but dependencies are not yet COMPLETED.
- READY: Dependencies satisfied; available for assignment.
- IN_PROGRESS: Agent is actively working in an isolated workspace.
- REVIEW: Implementation complete; awaiting Quality Gate (The Chief).
- APPROVED: Passed Quality Gate; ready for Integration.
- COMPLETED: Merged into the main branch and immutable.
- STUCK: Failed the TDD pulse repeatedly; requires Planner intervention.
- DEAD-LETTER: Logically impossible; requires Blueprint revision.
- DEPRECATED: Task is no longer required.

#### 3.8.2 Specification (Sxxxx) & Blueprint (Bxxxx) Statuses
- DRAFT: Being authored or revised.
- PROPOSED: Complete and awaiting Director approval.
- APPROVED: Architecture is frozen and ready for implementation.
- IMPLEMENTATION: Work is active on constituent tasks.
- VERIFIED: All constituent tasks are COMPLETED and validated.
- DEPRECATED: Superseded or retired.

#### 3.8.3 Project Phases (Facility State)
- BOOTSTRAPPING: Initial facility setup and environment verification.
- VISION: Analyst is active, defining product goals.
- PLANNING: Planner is active, decomposing specifications.
- IMPLEMENTATION: Governor is active, managing autonomous execution.
- REVIEW: Chief is active, facilitating the Quality Gate.
- STABILIZATION: Final audits and performance tuning.
- IDLE: No active orchestration phases running.

### 3.9 Architectural Purity (The Core & Shell)
- Ubiquitous: The system shall enforce a strict boundary between the Pure Core and the Effectful Shell.
- Ubiquitous: The system shall ensure all business logic resides in the Pure Core (deterministic, side-effect-free).
- Ubiquitous: The system shall isolate all side effects (I/O, database, network) in the Effectful Shell.
- Ubiquitous: The system shall prohibit the Pure Core from importing or directly calling Effectful Shell modules.

### 3.10 LLM-Optimized Source Standards (SCALPEL)
- Ubiquitous: The system shall maintain source files and documentation within cognitive thresholds optimized for LLM reasoning (e.g., <500 lines).
- Ubiquitous: The system shall enforce targeted modularity and strict Single Responsibility (SRP) at the module and file level.

## 4. ALTERNATIVE EXPLORATION
Single-agent reasoning setups or ad-hoc orchestration loops (e.g. basic shell scripts or single long prompt sessions) were considered but rejected. They lack the cognitive separation of concerns and quality gates required to prevent project-wide regressions and ensure codebase integrity under long-duration autonomous execution. Swarms utilizing specialized roles (Smith, Inspector, Auditor) decoupled via registry schemas are superior for industrial-scale guarantees.

## 5. GLOBAL TECHNICAL ENVIRONMENT
* Primary Language: Rust (`forge-core`, `forge-cli`, `furnace`).
* Architecture: Swarm CLI/Service with persistent orchestration loop (`Governor`) — structured as vertical spikes (RE-30) and closed user loops (RE-79).
* State Management: Registry JSON is Primary Source of Truth; transient state decoupled into `_runtime/pulses/`.
* Project Structure: Standard cargo workspace containing `crates/forge-core`, `crates/forge-cli`, and `crates/furnace`. Agent specs are embedded in the binary or project-local `forge/assets/agents/`. stdio and SSE transport protocols support MCP tool coordination.
* Code Style: Pure Core (business logic) is completely decoupled from Effectful Shell (I/O, database, network) and cannot import Effectful modules. Source files are kept under 500 lines (SCALPEL standard).
* Testing Strategy: Hermetic, deterministic testing without host leaks, interactive wiring verification (RE-81). Implementation code requires a failing test first (Red-Green-Refactor).
* Quality Gates: Automated Protocol Enforcer validating test compliance. Line coverage targets are set to 100% for the Pure Core and >=95% for the Effectful Shell. Mutation testing score (e.g., `cargo mutants`) target is 90%+. Formal verification (e.g., Kani) or property-based testing is mandated for critical modules.

## 6. SUCCESS CRITERIA
- Protocol Adherence: 0% of merged code shall violate the TDD pulse or coverage requirements.
- Atomic Pulse: 100% of implementation commits shall contain exactly one passing test and its minimal implementation.
- Mutation Score: The system shall maintain a high Mutation Score (e.g., 90%+) for all critical logic.
- Development Velocity: Rapid, atomic iterations monitored by "Time-to-Commit".
- Performance: Orchestration overhead under 2 seconds.
- Reliability: 100% traceability from commit back to EARS requirement.
- Portability: A single, zero-dependency binary capable of autonomous reasoning via the Anvil Engine.

## 7. CONSTRAINTS & BOUNDARIES
### 7.1 Constraints
- Safety: The system shall never commit or transmit secrets, API keys, or PII.
- Governance: New external dependencies require explicit justification in the Blueprint and Director approval.
- Recovery: Tasks failing the TDD pulse three times escalate to STUCK.
- Logic Gate: Impossible tasks escalate to DEAD-LETTER, mandating Blueprint Revision.
- Integrity: Manual file modifications within active agent workspaces are prohibited.
- Cleanliness: Tasks resulting in untracked files are failed.
- Source of Truth: Markdown views synchronize from JSON, not vice versa.
- Atomic Sync: Registry updates occur only after successful code merges.
- Traceability: Every commit prefixed with hierarchical Registry ID.

### 7.2 Non-Goals (The Forbidden Zone)
- Direct Main Access: No agent shall have direct write access to the main branch; all merges must pass through the Integrator.
- Historical Registry Persistence: Storing or tracking historical changes of symbols across commits in the SQLite database (focused on current state only).

## 8. OPERATIONAL PROTOCOLS
- Factory Loop: Circular factory where architectural intent is decomposed, implemented, verified, and integrated.

### 8.1 The Five-Phase Lifecycle
| Phase | Primary Agent | Trigger | Output | Director Involvement |
| :--- | :--- | :--- | :--- | :--- |
| 1. Vision | Analyst | vision | Sxxxx (Spec) | Point 1: Approval of Spec. |
| 2. Planning | Planner | Analyst Sync | Bxxxx (Blueprint) | Point 2: Optional review. |
| 3. Execution | Governor | Planner Approval | Verified Worktree | Monitoring: forge status. |
| 4. Quality Gate | Chief | Verification | Review Package | Point 3: Approval of Review Package. |
| 5. Integration | Integrator | Chief Approval | Integrated main | None (Autonomous) |

### 8.2 The Feedback Loops
- Inner Loop (The TDD Pulse): Smith executes Red->Green->Refactor. Atomic commit per phase.
- Middle Loop (Quality Enforcement): Foreman + Inspector + Auditor verify logic/protocol. Foreman mandates REWORK if failed.
- Outer Loop (Recursive Improvement): Foreman + Analyst + Planner perform Post-Pulse Reflection. Specifications are updated in the next cycle to remove friction.

### 8.3 The Hand-off Protocol
- Contractual Delegation: Every hand-off is a strict Contract containing: Task ID, Isolated Workspace path, EARS Requirements, and Spec Version.

### 8.4 Autonomous Delegation (The Chain of Command)
- Analyst Authority: Trigger PLANNER via facility_set_phase upon Sxxxx approval.
- Planner Authority: Trigger GOVERNOR via facility_set_phase upon Bxxxx approval.
- Governor Authority: Spawn FOREMEN for all READY tasks.
- Foreman Authority: Spawn CHIEF upon successful implementation verification.
- Chief Authority: Authorize INTEGRATOR upon Director approval of Review Package.

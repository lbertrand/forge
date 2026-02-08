# S0000: PRODUCT VISION

## 1. STATEMENT OF INTENT
**Forge** is a terminal-native, hierarchical multi-agent framework designed to transform Large Language Models into a disciplined, industrial-grade software agency. While Forge is initially used to build itself, it is designed as a **general-purpose software manufacturing facility** capable of developing applications across any technology stack (Rust, TypeScript, Python, etc.) and architecture (CLI, Web, UI). By enforcing absolute adherence to **Specification-Driven Development (SDD)** and **Test-Driven Development (TDD)**, Forge ensures architectural integrity and 100% test coverage through a decentralized swarm of specialized agents.

## 2. TARGET AUDIENCE
* **The Director:** Human software architects who require high-assurance code generation.
* **Autonomous Agencies:** Systems designed to build and maintain software with minimal human intervention.
* **Product Developers:** Teams building complex, cross-platform applications (including UI/UX heavy products).

## 3. CORE VALUES & FEATURES

### 3.1 Architectural Integrity (SDD)
* **Ubiquitous:** The system shall require a numbered technical specification (Sxxxx) for every feature.
* **Ubiquitous:** The system shall use **EARS syntax** for all functional requirements.
* **Ubiquitous:** The system shall maintain a **Hierarchical Registry** where the project is decomposed into **Blueprints (Bxxxx)**, and each Blueprint is further decomposed into atomic **Tasks (Txxx)**.
* **Ubiquitous:** The system shall support the definition of generic technology stacks as specified in the Product Vision (S0000) of the target project.

### 3.2 Industrial Quality (TDD)
* **Ubiquitous:** The system shall enforce a strict **Red-Green-Refactor** pulse.
* **Ubiquitous:** The system shall prohibit implementation code from being written until a failing test is established.
* **Ubiquitous:** The system shall maintain **100% line coverage** for all implementation modules.

### 3.3 Clean Room Isolation
* **Ubiquitous:** The system shall isolate every task within a unique **Git Worktree**.
* **Ubiquitous:** The system shall prevent agents from accessing files outside their assigned workspace.

### 3.4 Interface Agnosticism
* **Ubiquitous:** The system shall support both **CLI** and **UI-based** interactions (e.g., **Goose UI**).
* **Ubiquitous:** The system shall provide a consistent API for orchestration that allows for different frontend implementations.

### 3.5 Phase Transitions & Commands
* **Ubiquitous:** The system shall provide a unified command interface (via CLI or UI) to trigger phase transitions.
* **Ubiquitous:** The system shall automatically verify and launch the MCP Server (The Furnace) as a background process upon any forge command execution to ensure tool availability.
* **When the Director issues the 'init' command**, the system shall bootstrap the directory structure, Registry, and local Recipes.
* **When the Director issues the 'vision' command**, the system shall initiate the Vision Phase (spawning the Analyst).
* **When the Director issues the 'plan' command**, the system shall transition from the Vision Phase to the Planning Phase (spawning the Planner).
* **When the Director issues the 'work' command**, the system shall transition from the Planning Phase to the Implementation Phase (spawning the Foreman).
* **When the Director issues the 'status' command**, the system shall report the current phase and the real-time state of the Registry.
* **When the Director issues the 'review' command**, the system shall initiate the Quality Gate phase (spawning the Chief).
* **When the Director issues the 'merge' command**, the system shall integrate approved tasks into the main branch and prune workspaces.

### 3.6 Hierarchical Orchestration (The Team)
* **The Foreman (Orchestrator):** The system shall use a Foreman to manage task lifecycles and delegate to operational agents.
* **The Smith (Builder):** The system shall use a Smith to execute the TDD pulse (Red-Green-Refactor).
* **The Inspector (QA):** The system shall use an Inspector to validate functional correctness and logic against specifications.
* **The Auditor (Critic):** The system shall use an Auditor to enforce protocol compliance, security standards, and performance metrics.
* **The Chief (Lead Engineer):** The system shall use a Chief to facilitate the Quality Gate and present a consolidated **Review Package** containing Git Diffs, Test Execution Logs, and Auditor Compliance Reports to the Director for final approval.

### 3.7 The Delegation Contract
* **Ubiquitous:** The system shall enforce **Tool Restriction**, granting agents only the specific tools defined in their role's recipe.
* **Ubiquitous:** The system shall implement **Context Inheritance**, where sub-agents receive a strict subset of the project context (the "Contract") required for their specific task.

## 4. TECHNICAL CORE
* **Orchestration Language:** **Rust** (The Forge framework itself is built as a multi-crate workspace: `forge-core`, `forge-cli`, `the-furnace-mcp`).
* **Target Support:** Multi-language support (The agents shall be capable of writing code in any language mandated by a project's Vision).
* **Platform:** Cross-platform Terminal Interface and Web/GUI support (Goose UI).
* **Foundation:** Built atop **Goose AI Agent** and **Model Context Protocol (MCP)**.
* **State Management:** Git-backed Registry (JSON) using a strict **Hierarchical Parent-Child relationship** (Manifest -> Blueprints -> Tasks) and Markdown Specifications.
* **Recipe Portability:** The system shall support project-local agent recipes stored within the `.goose/recipes/` directory to ensure the facility's personas are versioned with the project.
* **Config Resolution:** The system shall resolve configuration via a strict hierarchy: Environment Variables > Project `config.json` > Global `config.json` > System Defaults.
* **Bootstrapping Path:** The system shall progress through three maturity phases:
    1. **The Furnace:** Minimum viable infrastructure (CLI/MCP).
    2. **The First Pour:** Autonomous build-out of core recipes.
    3. **The Masterpiece:** Delivery of a Unified Forge Binary.

## 5. SUCCESS CRITERIA
* **Protocol Adherence:** 0% of merged code violates the TDD pulse or coverage requirements.
* **Atomic Pulse:** 100% of implementation commits contain exactly one passing test and its minimal implementation.
* **Development Velocity:** Average "Time-to-Commit" for a single TDD pulse (Red-Green) is monitored to ensure rapid, atomic iterations.
* **Performance:** Task orchestration overhead (Worktree creation/Registry updates) remains under 2 seconds.
* **Reliability:** 100% traceability from a commit back to its originating EARS requirement.
* **UI Parity:** Full functional parity between the CLI and the Goose UI for all orchestration commands.
* **Portability:** The final framework can bootstrap a new project from zero without external dependencies beyond the Goose runtime.

## 6. CONSTRAINTS & BOUNDARIES
* **Safety:** The system shall never commit or transmit secrets, API keys, or PII.
* **Governance:** When a task involves new external dependencies, the system shall include the dependency justification in the Blueprint for Director review during the planning or review phase.
* **Recovery:** If a task fails the TDD pulse three times, the system shall escalate the task to 'STUCK' status and initiate a **Crisis Dialogue** with the Planner to evaluate technical blockers.
* **Logic Gate:** If a task is determined to be logically impossible under current constraints, the system shall move the task to 'DEAD-LETTER' status and mandate a **Blueprint Revision** by the Planner before any further attempts.
* **Recursive Feedback:** When a task is marked as STUCK or DEAD-LETTER, the system shall provide a mechanism to escalate the task back to the Planning Phase for architectural reassessment.
* **Integrity:** While an agent is active in a workspace, the system shall prohibit any manual file modifications within that workspace's directory to prevent state drift.
* **Atomic Sync:** The system shall update a task's status in the Registry and Specifications only after the associated code has been successfully merged.
* **Traceability:** Every commit shall be prefixed with its hierarchical Registry ID (e.g., `feat(B0001-T01): ...`).

## 7. NON-GOALS
* **General Purpose Chat:** Forge is not a chatbot; it is a software manufacturing facility.
* **Direct Main Access:** No agent shall ever have write access to the `main` branch.

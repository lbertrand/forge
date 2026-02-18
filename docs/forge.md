# FORGE: THE DISCIPLINED AI AGENCY
## Comprehensive Product Requirements Document & Implementation Guide

---

## 1. PROJECT VISION & CORE PHILOSOPHY
**Forge** is a terminal-native, hierarchical multi-agent framework built atop the **Goose AI Agent**. It transforms Large Language Models into a decentralized software agency by enforcing absolute adherence to the "Protocol" of code quality through **Specification-Driven Development (SDD)** and **Test-Driven Development (TDD)**.

The framework is built on three pillars:
1.  **Specification-Driven Development (SDD):** High-level features are decomposed into technical blueprints using **EARS syntax** before implementation.
2.  **Test-Driven Development (TDD):** Agents are programmatically prohibited from writing implementation code until a failing test is established.
3.  **Clean Room Isolation:** Concurrent development is managed via **Git Worktrees**, providing physical directory isolation for every task to prevent "filesystem drift".

---

## 2. THE TEAM (RECIPES)
Forge is powered by a suite of specialized **Goose Recipes**. A Recipe defines the System Prompt, persona, and specific MCP toolsets for a role.

### 2.1 Strategic Recipes (Interactive)
These Recipes are designed for direct interaction with the Director. They are launched as primary sessions and maintain a continuous dialogue loop until both the Director and the Agent are satisfied with the outcome.

* **The Analyst (The Visionary):** Engages in an open-ended dialogue to distill high-level inspiration into the **Product Vision** (`S0000_vision.md`). The session only concludes when the Director explicitly approves the final document.
* **The Planner (The Architect):** Collaborates with the Director to convert the Vision into technical **Blueprints** and **Tasks**. It iterates on the technical decomposition until the Director approves the execution plan.
* **The Chief (The Lead Engineer):** Facilitates the final quality gate. It presents Diffs, Test logs, and Inspector/Auditor notes to the Director for discussion. It is the authority that marks a task as `READY FOR MERGE` or sends it back for `REWORK`.

### 2.2 Operational Recipes (Automated Sub-agents)
These Recipes are designed to be invoked as **Goose Sub-agents** by the Foreman. While they can be run interactively for debugging, they typically operate autonomously.

* **The Smith (The Builder):** Executes the Red-Green-Refactor pulse. Toolset: File I/O, Shell, Test Runners.
* **The Inspector (The QA):** Validates functional correctness and edge cases. Toolset: Test Runners, Specification Reader.
* **The Auditor (The Critic):** Enforces the Protocol and security standards. Toolset: Static Analysis, Linter.
* **The Foreman (The Orchestrator):** The workspace orchestrator. It is a unique Recipe that manages the lifecycle of a task by delegating to other Operational Recipes.

### 2.3 The Infrastructure Layer (The Furnace)
* **The Furnace (MCP Server):** A persistent background process providing "skills" to Goose agents via the **Model Context Protocol (MCP)**.
    - **The Protocol vs. The Extension:** Technically, **The Furnace** is an MCP Server. In Goose terminology, it is integrated as an **Extension**.
    - **Lifecycle Control:** Unlike standard extensions managed solely by Goose, **The Forge CLI** act as a superior orchestrator. It verifies the Furnace state, performs pre-flight environment checks, and injects project-specific Recipes/Context before launching the Goose session.
    - **Core Skills:** 
        - **Workspace Management:** Atomic Git Worktree operations.
        - **Registry Operations:** Safe, multi-file updates to Blueprints and Tasks.
        - **Phase Management:** Tools to transition the project state (e.g., from Vision to Planning).

### 2.4 Recipe Examples (Conceptual)
Forge Recipes are standard Goose configurations.

* **The Analyst Recipe:**
  - `system_prompt`: "You are the Analyst. Your goal is to extract the product vision... Ask clarifying questions until the vision is crystal clear. The Director will trigger the next phase by typing `/forge plan`."
  - `tools`: `specification_editor`, `directory_browser`.
* **The Smith Recipe:**
  - `system_prompt`: "You are the Smith. You follow the TDD protocol strictly. Write tests before code..."
  - `tools`: `shell`, `file_editor`, `pytest_runner`.

---

## 3. THE STRUCTURE (THE FACILITY)
Forge maintains a language-agnostic directory structure to manage intent and state.

### 3.1 The Command Center (`forge/`)
* **`protocol.md`:** The absolute rules for TDD and agent behavior (The "Protocol").
* **`config.json`:** Resolved via hierarchy: Environment > Project > Global > Defaults.
* **`.goosehints`:** Project-specific instructions that teach Goose how to interact with the Forge CLI and MCP tools (e.g., supporting `/forge` style commands).

### 3.2 The Vault (`forge/specifications/`)
* Archive of numbered technical Specifications following **EARS syntax**.
* **Naming Convention:** `Sxxxx_description.md` (e.g., `S0001_core_logic.md`).

### 3.3 The Registry (`forge/registry/`)
A hierarchical, multi-file atomic registry mapping **S-level Specifications** to **B-level Blueprints**.
* **`manifest.json`:** Project metadata and index mapping `Sxxxx` to `Bxxxx`.
* **`blueprints/BXXXX/`:** Directory for a specific technical design.
    * **`manifest.json`:** Blueprint-level state and reference to parent `Sxxxx`.
    * **`tasks/TXXX.json`:** Individual task data (e.g., `B0001-T001`).
        * **Dependencies (Depends On):** List of task IDs that must be `DONE` before this task can start.
        * **Blocking (Blocks):** List of task IDs that are waiting on this task. This is the inverse of the dependency list, providing dual-indexed traversal for the Foreman's scheduler.

### 3.4 Execution Areas
* **Workspaces (`forge/workspaces/`):** Temporary Git Worktrees for parallel execution.
* **The Sandbox:** Restricted execution layer (Docker/Firejail/<?>) isolating agent commands.

---

## 4. THE UNIVERSAL TDD PULSE (OPERATIONAL LOGIC)
The Foreman enforces a strict protocol within every Workspace:
1.  **RED Phase:** The Smith writes a test; the Foreman verifies failure (Exit Code > 0).
2.  **GREEN Phase:** The Smith writes minimal implementation; the Foreman verifies success (Exit Code 0).
3.  **REFACTOR Phase:** The Inspector and Auditor review the code; the Smith polishes while keeping tests green.
4.  **CIRCUIT BREAKER:** If an agent fails "Green" in 3 attempts, the task is marked `STUCK` and escalated back to the Planner.

---

## 5. COMMAND SUITE (THE SMART LAUNCHER)
The `forge` CLI acts as a smart orchestrator that prepares the environment and launches Goose with the correct persona and context. Every `forge` command (except `init`) begins by verifying that **The Furnace** (the Engine) is lit, launching it as a background process if necessary to ensure tool availability and state continuity.

**Fluid Transitions:** The Director can trigger phase transitions without leaving the active Goose session. By typing a command (e.g., `/forge plan`), the Director instructs the active agent to execute the corresponding `forge` CLI command. The agent uses its shell tools to launch the next phase, preserving the project context.

* **`forge init`:** 
    - Bootstraps directories and Registry.
    - **Goose Validation:** Verifies `goose` is installed and accessible.
    - **Furnace Setup:** Configures the MCP server path and validates the environment.
    - **Configuration:** Deploys project-local Recipes, `.goosehints`, and the Protocol.
* **`forge vision [--ui|--cli]`:** Launches the **Analyst** recipe for an interactive requirement elicitation session.
* **`forge plan [--ui|--cli]`:** Launches the **Planner** recipe for a continuous, interactive session to decompose the Vision into Blueprints and Tasks.
* **`forge work`:** Launches the **Foreman** (The Orchestrator) to process `PENDING` tasks. The Foreman uses the Registry's dependency graph to maximize parallelization while respecting blocking tasks.
* **`forge status`:** A high-fidelity operational dashboard displaying the real-time state of the Registry, dependencies, and active Workspaces.
* **`forge review [--ui|--cli]`:** Presents a prioritized list of tasks in `REVIEW` status. **The Chief** facilitates the review of tasks in their dependency order. The session for each task concludes with:
    - **APPROVED:** Marks the task as `READY FOR MERGE`.
    - **REWORK (Implementation):** Sends the task back to the **Foreman** for the **Smith** to fix.
    - **REWORK (Design):** Escalates the task back to the **Planner** for architectural adjustment.
* **`forge merge`:** Merges all tasks marked as `READY FOR MERGE` into the main branch, respecting the dependency sequence, and prunes associated Worktrees.

---

## 6. SAFETY & ISOLATION
* **Containment:** Agents are prohibited from accessing files outside their assigned Workspace.
* **Traceability:** Every commit is prefixed with its ID from the Registry (e.g., `feat(B0001-T01): ...`).
* **Atomic Sync:** Statuses are updated in the Markdown Specification (`Sxxxx`) only after verification and manual merge approval.
---

## 7. DELEGATION & SUB-AGENT ORCHESTRATION
Forge leverages Goose's native sub-agent capabilities to create a hierarchical swarm.

*   **Recipe-Based Delegation:** The Foreman utilizes the Goose `subagent` tool to spawn the Smith, Inspector, and Auditor. Each sub-agent is initialized with its corresponding **Forge Recipe**, ensuring it boots with the correct persona and restricted toolsets.
*   **Context Inheritance:** Sub-agents inherit a "Contract" from the Foreman via the `subagent` call. This includes the specific Task JSON, the relevant Specification snippet, and the Protocol.
*   **Tool Restriction:** To prevent "hallucination-driven destruction," sub-agents are only granted the MCP tools defined in their Recipe (e.g., the Auditor cannot write implementation code).
*   **Recursive Escalation:** If a Smith fails the TDD pulse, it reports failure to the Foreman. If the Foreman cannot resolve the environment/filesystem issue, it escalates to the Planner to adjust the Technical Blueprint.

---

## 8. THE OPERATIONAL LIFECYCLE (THE CIRCULAR FLOW)

The Forge operates as a circular factory where architectural intent is decomposed, implemented, verified, and integrated through a series of specialized hand-offs.

### 8.1 The Hierarchical Loops

1.  **The Outer Loop (Strategic Alignment):**
    *   **Trigger:** `forge vision` / `forge plan`
    *   **Agents:** Analyst + Planner
    *   **Goal:** Continuous alignment of technical Blueprints with the Product Vision.

2.  **The Middle Loop (Operational Orchestration):**
    *   **Trigger:** `forge work`
    *   **Agents:** Governor + Foreman + Chief
    *   **Goal:** Management of the task lifecycle from PENDING to APPROVED.

3.  **The Inner Loop (Technical Execution - The TDD Pulse):**
    *   **Trigger:** Foreman Delegation
    *   **Agents:** Smith + Inspector + Auditor
    *   **Goal:** Atomic implementation of EARS requirements with 100% test coverage.

### 8.2 The Director's Command Suite

| Command | Phase | Primary Agent | Outcome |
| :--- | :--- | :--- | :--- |
| `forge vision` | **Vision** | Analyst | Creates/Updates **Specifications (Sxxxx)**. |
| `forge plan` | **Planning** | Planner | Decomposes Specs into **Blueprints (Bxxxx)** and **Tasks (Txxx)**. |
| `forge work` | **Execution** | Governor | Autonomously drives the **Smith**, **Inspector**, and **Auditor**. |
| `forge status` | **Monitoring** | N/A | Provides a condensed view of the Registry and active pulses. |
| `forge review` | **Quality Gate** | Chief | Spawns the Chief to present a **Review Package** for a completed task. |
| `forge merge` | **Integration** | Merge Engine | Integrates code into `main`, prunes workspaces, and syncs Registry. |

### 8.3 Autonomous Hand-offs (Level 4 Autonomy)

To minimize Director intervention, the facility implements automated escalation paths:

1.  **Governor -> Planner (Crisis Recovery):** When a task becomes `STUCK` (3 failures), the Governor autonomously spawns the **Planner** to analyze the Crisis Dashboard and revise the Blueprint.
2.  **Planner -> Analyst (Vision Realignment):** When a Blueprint revision requires a fundamental change to the Product Vision (`S0000`), the Planner spawns the **Analyst** for a Strategic Alignment pulse.
3.  **Governor (Idle) -> Heartbeat:** When in `--continuous` mode and the queue is empty, the Governor enters a polling state to await new work without exiting.

---

## 9. THE FORGE FLOW DIAGRAM
The following diagram illustrates the lifecycle of a feature within the Forge facility.

```mermaid
graph TD
    %% Strategic Layer
    Director((Director/User)) -->|Inspiration| Analyst[The Analyst]
    Analyst -->|Product Vision| Vault[(The Vault)]
    Vault -->|S-Level Specification| Planner[The Planner]
    Planner -->|Technical Blueprint| Registry[(The Registry)]

    %% Operational Layer
    Registry -->|Task TXXX| Foreman[The Foreman]
    Foreman -->|Initialize| Workspace[[Workspace/Worktree]]
    
    subgraph "The TDD Pulse"
        Foreman -->|Delegate: RED| Smith[The Smith]
        Smith -->|Write Failing Test| Workspace
        Workspace -->|Test Failed| Foreman
        
        Foreman -->|Delegate: GREEN| Smith
        Smith -->|Minimal Code| Workspace
        Workspace -->|Test Passed| Foreman
        
        Foreman -->|Delegate: REFACTOR| Inspector[The Inspector] & Auditor[The Auditor]
        Inspector -->|Validate Logic| Workspace
        Auditor -->|Check Standards| Workspace
    end

    %% Finalization
    Inspector & Auditor -->|Approval| Foreman
    Foreman -->|Status: REVIEW| Chief[The Chief]
    Director -->|Interact| Chief
    
    Chief -->|REJECT: Implementation| Foreman
    Chief -->|REJECT: Design| Planner
    Chief -->|APPROVE| READY[[Status: READY FOR MERGE]]
    
    READY -->|forge merge| Main((Main Branch))
    Main -->|Prune| Workspace
    Main -->|Final Sync| Registry
```

---

## APPENDIX A: END-TO-END OPERATIONAL EXAMPLE
This example demonstrates the construction of a **Weather CLI** starting from an empty directory `/weather-app`.

### Phase 1: Ignition (`forge init`)
The Director initializes the facility.
*   **Action:** Forge verifies the `goose` installation, creates the directory structure, and deploys the `.goosehints` and Forge Recipes to `.goose/recipes/`.
*   **Result:** The "Facility" is ready for operations.

### Phase 2: Inspiration (`forge vision --ui`)
The Director defines the "North Star" via the Goose UI.
*   **Interaction:** **The Analyst (The Visionary)** leads a dialogue. Director: "I want a Python CLI for weather." Analyst: "Should we support multiple providers?" Director: "Just OpenWeatherMap for now."
*   **Result:** `forge/specifications/S0000_product_vision.md` is approved and saved.

### Phase 3: Blueprinting (`forge plan --ui`)
The Director and Agent collaborate on the technical architecture.
*   **Interaction:** **The Planner (The Architect)** proposes a decomposition. They iterate on the design until the Director approves the creation of:
    - `S0001_api_integration.md` (Blueprint `B0001`)
    - `S0002_cli_interface.md` (Blueprint `B0002` - depends on `B0001`)
*   **Result:** The Registry is populated with tasks (e.g., `B0001-T01`, `B0001-T02`, `B0002-T01`).

### Phase 4: Construction (`forge work`)
The Foreman begins autonomous execution.
*   **Action:** **The Foreman** identifies that `B0001-T01` has no dependencies and spawns **The Smith** in a new Git Worktree.
*   **TDD Pulse:** The Smith writes a failing test for the API client, implements the logic, and passes it to **The Inspector** and **The Auditor**.
*   **Parallelism:** Once `B0001-T01` is nearing completion, the Foreman prepares to launch tasks for `B0002` as soon as their dependencies in `B0001` are satisfied.

### Phase 5: The Quality Gate (`forge review --ui`)
The Director performs a bulk review of completed work.
*   **Interaction:** **The Chief** presents a dashboard of tasks in `REVIEW` status. The Director reviews `B0001-T01` and `B0001-T02` in order.
*   **Result:** The Director approves both; they are marked `READY FOR MERGE`.

### Phase 6: Integration (`forge merge`)
The Director integrates the approved features.
*   **Action:** Forge merges the validated code into `main` in the correct dependency order, prunes the worktrees, and updates the Specifications to reflect the new project state.
*   **Result:** The Weather CLI core API is now part of the codebase.

---

## APPENDIX B: SELF-BOOTSTRAPPING STRATEGY (BUILDING THE FORGE)
This appendix outlines the "Self-Hosting" path: how the Forge agency builds itself from an empty directory.

### Phase 0: The Primordial Spark (Manual Foundation)
Before the agency can breathe, a human Director must establish the "Genetic Code."
*   **Action:** Create the `/forge` project directory, `git init`, and manually author the core documents: `README.md`, `docs/forge.md` (this PRD), and `docs/protocol.md`.
*   **Setup:** Initialize the development environment and define the project manifest to track the bootstrap dependencies.

### Phase 1: The Furnace (Engine & CLI Bootstrap)
The Director manually constructs the minimum viable infrastructure.
*   **The Furnace:** Manually implement the **MCP Server** (The Furnace) with two critical toolsets: `registry_ops` (atomic JSON updates) and `workspace_ops` (git worktree management).
*   **The CLI:** Implement the `forge init` command to deploy the directory structure and local `.goosehints`.
*   **The Ignition:** Run `forge init` to formalize the project's own layout.

### Phase 2: The Architect's Dream (Self-Vision & Planning)
The agency is used to define its own remaining features.
*   **Interaction:** Run `forge vision` to re-ingest this PRD. The Director and **Analyst** align on the "Self-Build" goal.
*   **Interaction:** Run `forge plan` to decompose the remaining CLI commands and the specialized Recipes (Smith, Inspector, Auditor) into the Registry.

### Phase 3: The First Pour (Autonomous Build-out)
The agency begins to manufacture its own components.
*   **Action:** Implement the **Foreman** Recipe.
*   **Execution:** Run `forge work`. The Foreman identifies pending tasks in the Registry and spawns the **Smith** to build them within Workspaces.

### Phase 4: The Masterpiece (The Unified Binary)
The Forge achieves "Escape Velocity" through consolidation.
*   **Consolidation:** The agency implements the "Forge Consolidation" task—packaging the CLI, **The Furnace**, and all Recipes into a single, portable **Unified Forge Binary**.
*   **Validation:** The Director runs the final binary in a clean environment to ensure it can bootstrap a new project from zero.
*   **The Hand-off:** The Forge is now a standalone tool, capable of being deployed anywhere to "light the furnace" for any new software venture.
```
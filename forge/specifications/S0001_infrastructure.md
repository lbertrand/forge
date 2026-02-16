# S0001: INFRASTRUCTURE FOUNDATION
Status: IMPLEMENTATION
## 1. STATEMENT OF INTENT
This specification defines the foundational infrastructure for the Forge software manufacturing facility. It covers the core CLI orchestration, the MCP-based toolserver (The Furnace), and the atomic registry management system. This infrastructure is essential for enabling the self-bootstrapping process and subsequent autonomous operations.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 CLI Orchestration (The Smart Launcher)
- **Ubiquitous:** The `forge` CLI shall provide a unified entry point for all facility operations as a **single binary**.
- Ubiquitous: The system shall automatically verify if the MCP Server (The Furnace) is available before executing any command that requires tools.
- **Ubiquitous:** The binary shall include a subcommand (e.g., `forge furnace`) that the Smart Launcher invokes to start the facility's toolset via **stdio** or **SSE**.
- **Ubiquitous:** The `forge` binary shall embed the core Forge Recipes (Analyst, Planner, Foreman, Smith, Inspector, Auditor, Chief) as internal assets.
- Ubiquitous: When the Furnace is not running via SSE, the system shall launch it via stdio (or background process for SSE if configured) and verify its availability via a heartbeat check.
- Ubiquitous: When the Director issues the `init` command, the system shall:
    - **Verify the environment for the required dependencies defined in the project's Technology Stack Manifest.**
    - Bootstrap the directory structure and deploy recipes (extracting embedded ones if not present).
    - Initialize the project manifest.
- Ubiquitous: When the Director issues the `update` command, the system shall:
    - Identify differences between embedded facility assets and the local project files.
    - Synchronize recipes and protocols by overwriting with updated templates.
    - Use **Block-Based Merging** for shared configuration files (.gitignore, .goosehints), updating only the sections within Forge-defined markers while preserving project-specific content.
    - Refuse the update if the workspace contains uncommitted changes.
- Ubiquitous: When the Director issues orchestration commands (`vision`, `plan`, `work`, `review`, `merge`), the system shall trigger the corresponding phase transitions as defined in the Product Vision (S0000).
- Ubiquitous: When the Director issues the `review` command, the system shall execute the project's mandated quality gates (e.g., `test`, `style`, `static_analysis`, `coverage`) as defined in the facility configuration and report a failure if any gate is not satisfied.
- Ubiquitous: When the Director issues the `status` command, the system shall report the current phase and the real-time state of the Registry.
- **Ubiquitous:** (RE-30) The system shall require a **Technology Stack Manifest** in the Project Registry that explicitly defines the compilers, package managers, and runtime environments allowed for the project.

### 2.2 The Furnace (MCP Toolserver)
- **Ubiquitous:** The Furnace shall expose a Model Context Protocol (MCP) interface for agents.
- Ubiquitous: The system shall support both stdio and SSE over HTTP (via SSE over HTTP) transport layers.
- **Ubiquitous:** The **stdio** transport shall be the primary interface for the bootstrapping phase.
- **Ubiquitous:** The Furnace shall maintain an `audit.log` in the `forge/` directory that records every MCP tool call, including parameters, timestamps, and results.
- **Ubiquitous:** All Registry manipulation logic shall reside exclusively in the **`forge-core`** crate to ensure a single source of truth.
- **Ubiquitous:** The `forge-core` crate shall implement a **Protocol Validator** that analyzes git history and test logs to enforce TDD compliance.
- Ubiquitous: The system shall provide a `registryops` toolset for atomic, thread-safe updates to the JSON registry, acting as a thin wrapper around `forge-core`.
- Ubiquitous: The system shall provide a `workspaceops` toolset for managing Git Worktrees and ensuring clean-room isolation.
- Ubiquitous: The system shall maintain a persistent state of active workspaces and their associated task IDs.
- Ubiquitous: The system shall provide a `subagent` tool for spawning isolated agent sessions.
- Ubiquitous: When an agent invokes the `subagent` tool, the system shall inject the target Task ID and Workspace Path into the sub-agent's environment and provide access to the parent's audit trail context.

### 2.3 Atomic Registry Management
- Ubiquitous: The system shall maintain a hierarchical registry (Manifest -> Blueprints -> Tasks).
- **Ubiquitous:** The Registry JSON files shall be treated as the absolute Primary Source of Truth for project state.
- **Ubiquitous:** The registry logic shall enforce the standardized status vocabulary for Tasks, Blueprints, Specifications, and Project Phases as defined in the Product Vision (S0000).
- **Ubiquitous:** The implementation status of higher-level entities (Blueprints, Specifications) shall be **computed dynamically** from the aggregate status of their constituent tasks.
- **Ubiquitous:** Redundant status fields in structural manifests shall be eliminated to prevent synchronization drift.
- **Ubiquitous:** All registry updates shall be performed via an **Atomic Transaction wrapper** that handles both process-level (file) locking and thread-level (memory) synchronization.
- **Ubiquitous:** All registry updates shall preserve referential integrity between tasks and specifications.
- Ubiquitous: The system shall prevent concurrent modification of the same registry entry by multiple agents.

### 2.4 EARS-Compliant Requirement Tracking
- Ubiquitous: The system shall parse and validate EARS syntax within Specification files.
- Ubiquitous: The system shall map every atomic task (Txxx) to at least one EARS requirement in the parent Specification.

## 3. TECHNICAL CONSTRAINTS
- **Language:** Rust (for CLI, Core, and MCP Server).
- **Concurrency:** Use `tokio` for asynchronous operations and background process management.
- **Persistence:** JSON for the Registry, Markdown for Specifications.
- **Git Integration:** Direct use of `git` CLI for worktree management.

## 4. SUCCESS CRITERIA
- `forge init` successfully creates a functional Forge environment.
- The Furnace launches and terminates correctly as a background process.
- Registry updates are proven to be atomic via stress tests.
- 100% line coverage for the infrastructure core.

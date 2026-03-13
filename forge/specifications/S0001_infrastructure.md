# S0001: INFRASTRUCTURE FOUNDATION
Status: VERIFIED

## 1. STATEMENT OF INTENT
This specification defines the foundational infrastructure for the Forge software manufacturing facility. It covers the core CLI orchestration, the MCP-based toolserver (The Furnace), and the atomic registry management system. The facility is implemented in Rust, utilizing `tokio` for async operations and the `git` CLI for worktree management.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 CLI Orchestration (The Smart Launcher)
- Ubiquitous: The system shall provide the `forge` CLI as a unified entry point for all facility operations as a **single binary**.
- Ubiquitous: The system shall automatically verify if the MCP Server (The Furnace) is available before executing any command that requires tools.
- Ubiquitous: The system shall provide a subcommand (`forge furnace`) that the Smart Launcher invokes to start the facility's toolset via **stdio** or **SSE**.
- Ubiquitous: The system shall ensure the `forge` binary embeds the core Forge Specs as internal assets.
- Event-driven: When the Director issues the `init` command, the system shall bootstrap the directory structure and initialize the project manifest.
- Event-driven: When the Director issues the `update` command, the system shall synchronize specs and protocols by overwriting with updated templates while preserving project markers.
- Event-driven: When the Director issues orchestration commands (`vision`, `plan`, `work`, `review`, `merge`), the system shall trigger the corresponding phase transitions.
- Event-driven: When the Director issues the `review` command, the system shall execute mandated quality gates (RE-25, RE-26).
- Event-driven: When the Director issues the `status` command, the system shall report the real-time state of the Registry.

### 2.2 The Furnace (MCP Toolserver)
- Ubiquitous: The system shall ensure The Furnace exposes a Model Context Protocol (MCP) interface for agents.
- Ubiquitous: The system shall ensure The Furnace maintains an `audit.log` in the `forge/` directory that records every MCP tool call (Ref: B0003-T13).
- Ubiquitous: The system shall ensure all Registry manipulation logic resides exclusively in the **`forge-core`** crate to ensure a single source of truth (RE-11).
- Ubiquitous: The system shall implement a **Protocol Validator** within the `forge-core` crate that analyzes git history and test logs to enforce TDD compliance (RE-1 to RE-4).
- Ubiquitous: The system shall provide a `registryops` toolset for atomic, thread-safe updates to the JSON registry.
- Ubiquitous: The system shall provide a `workspaceops` toolset for managing Git Worktrees (RE-7).

### 2.3 Atomic Registry Management
- Ubiquitous: The system shall maintain a hierarchical registry (Manifest -> Blueprints -> Tasks).
- Ubiquitous: The Registry JSON files shall be treated as the absolute Primary Source of Truth (RE-11).
- Ubiquitous: The implementation status of higher-level entities shall be **computed dynamically** from constituent tasks (RE-19).
- Ubiquitous: All registry updates shall be performed via an **Atomic Transaction wrapper** that handles process-level and thread-level locking.

### 2.4 EARS-Compliant Requirement Tracking
- Ubiquitous: The system shall parse and validate EARS syntax within Specification files (RE-13).
- Ubiquitous: The system shall map every atomic task (Txxx) to at least one EARS requirement in the parent Specification.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- **GIVEN** multiple agents attempting to update the Registry simultaneously, **WHEN** race conditions occur on `manifest.json`, **THEN** the system shall ensure atomicity.
- **GIVEN** a sub-agent attempting to access files, **WHEN** the files are outside its `forge/workspaces/<task_id>` directory, **THEN** the system shall block the isolation breach.
- **GIVEN** a sub-agent being spawned, **WHEN** it has an incompatible or outdated Spec version, **THEN** the system shall detect the spec mismatch.
- **GIVEN** a task is completed or aborted, **WHEN** Git Worktrees are not pruned, **THEN** the system shall prevent orphaned worktrees from leading to storage exhaustion.
- **GIVEN** a task with too many EARS requirements, **WHEN** it leads to context window exhaustion, **THEN** the system shall handle the context overload.

### 3.2 Provable Properties (Invariants)
- **P-1 (Status Monotonicity):** A task's status shall only transition forward (e.g., PENDING -> READY -> IN_PROGRESS -> REVIEW -> COMPLETED), except when explicitly reset for REWORK.
- **P-2 (Registry Atomicity):** Any Registry update operation shall either succeed entirely or fail without modifying any file.
- **P-3 (Worktree Hermeticity):** No file modification outside the assigned workspace path shall be permitted during a task pulse.
- **P-4 (Coverage Integrity):** The aggregate line coverage of the `src/` directory shall never decrease after an APPROVED merge.

## 4. SUCCESS CRITERIA
- `forge init` creates a functional Forge environment.
- Registry updates are proven to be atomic via stress tests.
- 100% line coverage for the infrastructure core (RE-4).

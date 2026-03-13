# B0008: APPEND-ONLY SPECIFICATION & RUNTIME HYGIENE PROTOCOL
Status: VERIFIED

## 1. OBJECTIVE
This blueprint executes the transition to an append-only specification model (S0008). It dismantles the legacy Proposal system, establishes the strict `.runtime/` namespace for ephemeral facility state, and automates the archival sweep of execution artifacts (logs, dashboards, reflections).

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
The system transitions to an append-only specification model by dismantling the legacy Proposal architecture and establishing the strict `.runtime/` namespace for ephemeral facility state.

#### Component Changes
- **Registry Schema (`forge-core/src/registry.rs`)**: Strips `Proposal` structs and updates paths.
- **Agent Directives (`forge/assets/agents/`)**: Re-educates Analyst and Planner on the Append-Only protocol.
- **Workspace Manager (`forge-core/src/workspace.rs`)**: Migrates worktrees and locks to `.runtime/`.
- **Governor Orchestration (`forge-cli/src/commands/`)**: Updates crisis and work loops to use the `.runtime/` namespace.

#### Archival Sweep Logic
Upon successful transition to `COMPLETED`, the `merge` command will physically move files from `.runtime/` and `reflections/` into `forge/archives/{BlueprintID}/`. This ensures the root workspace remains lean and only contains current state.

#### Removed Structures
The `Proposal` and `ProposalStatus` structs are entirely deleted from `crates/forge-core/src/pure/task_machine.rs` and `crates/forge-core/src/registry.rs`.

### 2.2 External Dependencies
- None

## 3. BDD SCENARIOS (RE-31)
- **GIVEN** a task transitions to COMPLETED **WHEN** the `merge` command is executed **THEN** all files in `.runtime/` and `reflections/` related to that task shall be moved to the archival directory.
- **GIVEN** the facility is running **WHEN** ephemeral files (locks, worktrees) are created **THEN** they shall be stored exclusively within the `forge/.runtime/` namespace.
- **GIVEN** an Analyst or Planner agent **WHEN** drafting updates **THEN** they shall follow the append-only specification protocol without modifying previous entries.

## 4. SUCCESS CRITERIA
- Total removal of `Proposal` and `ProposalStatus` from the codebase.
- All ephemeral facility state (workspaces, locks, crisis files) consolidated in `forge/.runtime/`.
- Automated archival of artifacts upon task completion, verified by file system checks.
- Aggregate code coverage restored to at least 95% after refactoring.

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0008-T01 | Dismantle Legacy Proposal Architecture | COMPLETED |
| B0008-T02 | Establish the Runtime Namespace | COMPLETED |
| B0008-T03 | Implement the Archival Sweep in forge merge | COMPLETED |
| B0008-T04 | Restore 95% Aggregate Coverage | COMPLETED |

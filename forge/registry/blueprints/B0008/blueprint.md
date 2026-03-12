# B0008: APPEND-ONLY SPECIFICATION & RUNTIME HYGIENE PROTOCOL
Status: IMPLEMENTATION

## 1. ARCHITECTURAL ROLE
This blueprint executes the transition to an append-only specification model (S0008). It dismantles the legacy Proposal system, establishes the strict `.runtime/` namespace for ephemeral facility state, and automates the archival sweep of execution artifacts (logs, dashboards, reflections).

## 2. COMPONENT BOUNDARIES
- **Registry Schema (`forge-core/src/registry.rs`)**: Stripping `Proposal` structs and updating paths.
- **Agent Directives (`forge/assets/agents/`)**: Re-educating the Analyst and Planner on the Append-Only protocol.
- **Workspace Manager (`forge-core/src/workspace.rs`)**: Migrating worktrees and locks to `.runtime/`.
- **Governor Orchestration (`forge-cli/src/commands/`)**: Updating crisis and work loops to use the `.runtime/` namespace and implementing the Archival Sweep in `merge.rs`.

## 3. TECHNICAL DESIGN
- **Namespace Migration**: 
    - `forge/workspaces/` -> `forge/.runtime/workspaces/`
    - `forge/crisis/` -> `forge/.runtime/crisis/`
    - `forge/audit/` -> `forge/.runtime/audit/`
    - `forge/furnace.lock` -> `forge/.runtime/furnace.lock`
- **Archival Sweep (`merge.rs`)**: Upon successful transition to `COMPLETED`, the `merge` command will physically move files from `.runtime/` and `reflections/` into `forge/archives/{BlueprintID}/`.

## 4. DATA STRUCTURES & INTERFACES

### 4.1 Removed Structures
The `Proposal` and `ProposalStatus` structs will be entirely deleted from `crates/forge-core/src/pure/task_machine.rs` and `crates/forge-core/src/registry.rs`.

## 5. TASK DECOMPOSITION

| ID | Title | Status |
|----|-------|--------|
| B0008-T01 | Dismantle Legacy Proposal Architecture | PENDING |
| B0008-T02 | Establish the Runtime Namespace | PENDING |
| B0008-T03 | Implement the Archival Sweep in forge merge | PENDING |

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0008-T01 | Dismantle Legacy Proposal Architecture | COMPLETED |
| B0008-T02 | Establish the Runtime Namespace | PENDING |
| B0008-T03 | Implement the Archival Sweep in forge merge | PENDING |
| B0008-T04 | Restore 95% Aggregate Coverage | COMPLETED |

# B001: INTEGRATION & CRISIS MANAGEMENT

## 1. OBJECTIVE
- INTENT: Define the finalization and escalation layers of the Forge facility to ensure stable growth.
- GOAL: Formalize the protocols for integrating approved code and provide structured recovery for implementation blockers.

## 2. TECHNICAL DESIGN (RE-34)

### 2.1 Architecture Overview
- **SEQUENTIAL INTEGRATION:** Implementation of the `forge merge` engine that uses topological analysis to integrate tasks in strict dependency order.
- **WORKTREE PRUNING:** Automated cleanup of task worktrees and temporary environments immediately following a verified merge into the main branch.
- **CRISIS STATE MACHINE:** Centralized handling of STUCK and DEAD-LETTER statuses, ensuring that failures trigger a strategic architectural review instead of infinite retry loops.
- **DASHBOARD GENERATION:** A diagnostic capture layer that aggregates agent logs and pulse state into a Crisis Dashboard Failure Report for the Planner.

### 2.2 Interface Contracts (RE-26)
- `forge merge` engine: accepts `Vec<GlobalId>` in dependency order, returns `Result<()>`.
- Crisis Dashboard: accepts `Task` + audit log path, returns structured `Crisis` JSON.

### 2.3 I/O Boundary & Trait Abstractions (RE-51, RE-52)
- `git2` / shell `Command` for merge operations: Trait: `GitIntegrator` | Real impl: `git_ops.rs` | Test double: `MockGitIntegrator`
- Filesystem archival: Trait: `Archiver` | Real impl: `archival.rs` | Test double: `MockArchiver`

### 2.4 Provable Properties (Invariants)
- P-1 (Integration Order): No task SHALL be merged into the main branch until 100% of its dependencies are already COMPLETED.
- P-2 (Archival Guarantee): Every pulse history and agent log associated with a merged task MUST be archived to the specification's archive folder.
- P-3 (Pruning Safety): The system SHALL NOT prune a worktree that contains untracked files or uncommitted changes.

### 2.5 Hyrum's Law Awareness
- `AtomicTransaction` file-locking behavior is an observable side effect — do not depend on lock timing in tests.

### 2.6 External Dependencies (RE-32)
- `git2`: existing approved dependency.

## 3. BDD SCENARIOS (RE-18)

### 3.1 Edge Case Catalog
- **Partial Integration Failure:** GIVEN a multi-task merge operation, WHEN one task fails to merge due to a code conflict, THEN the system SHALL halt and prevent subsequent dependent tasks from merging.
- **Dashboard Context Preservation:** GIVEN a task with massive log output, WHEN it reaches a crisis state, THEN the system SHALL ensure the final 50 lines of each pulse are preserved in the failure report.
- **Registry Race:** GIVEN two integration processes running simultaneously, WHEN they attempt to update the Registry manifest, THEN the `AtomicTransaction` layer SHALL ensure sequential consistency.

## 4. SUCCESS CRITERIA
- RE-18 Compliance: 100% of tasks merged according to their defined topological order.
- Traceability: Every integrated commit in the main branch is linked to a verified task audit trail.
- Workspace Hygiene: 0 orphaned worktrees or temporary artifacts remain after a successful integrated merge.

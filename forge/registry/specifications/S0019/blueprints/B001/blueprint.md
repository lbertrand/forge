# B001: Autonomous Integration Agent (The Integrator)

## 1. OBJECTIVE
- INTENT: Satisfy S0019 by defining the core logic and interface contracts for the Integrator agent.
- GOAL: Standardize agent-led git merging, post-merge verification loops, and fallback error handling.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
The Integrator agent runs inside a dedicated workspace or the root workspace to merge branches. It invokes the `MergeEngine` to check and execute the git merge, resolves conflicts (e.g. registry JSON conflicts), runs the global tests using `cargo test`, and transitions the task status via the `transition_task` tool. Additionally, the manual `merge` subcommand in the CLI command routing is removed once the Integrator agent is fully operational.

### 2.2 Interface Contracts (RE-29)
- `MergeEngine`: Handles branch merge checking, fast-forwarding, and rollback.
- `ConflictResolver`: Implements heuristics for resolving JSON conflicts in `manifest.json`.

### 2.3 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- Git Command Execution: Trait: `GitExecutor` | Real impl: `RealGitExecutor` | Test double: `MockGitExecutor`
- State Transitions: Trait: `RegistryManager` | Real impl: `RealRegistryManager` | Test double: `MockRegistryManager`

### 2.4 Hyrum's Law Awareness
- Concurrent merges on the main branch must be serialized; parallel Integrator instances could cause git locking exceptions.

### 2.5 External Dependencies (RE-35)
- `git` binary: Command-line tool for source control operations.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- Successful Integration: GIVEN a task branch, WHEN merge is executed and tests pass, THEN the branch SHALL be merged and task transitioned to COMPLETED.
- Merge Conflict: GIVEN a task branch with conflicts, WHEN merge is executed, THEN the Integrator SHALL either resolve registry conflicts or escalate to STUCK.
- Test Regression: GIVEN a merged codebase that fails cargo test, WHEN verified, THEN the Integrator SHALL rollback the merge and set task status to `REWORK_REQUIRED`.

### 3.2 Provable Properties (Invariants)
- P-1 (Zero Main Contamination): No broken commits shall persist on the main branch.
- P-2 (Merge Atomicity): Git merge operations must be fully committed or cleanly rolled back; partial merges are prohibited.

## 4. SUCCESS CRITERIA
- 100% of integration pulses are atomic and leave the main branch compile-clean.

<!-- 
PLANNER WARNING: 
When generating tasks from this blueprint, they MUST be Thin Vertical Slices. 
Tasks should implement testable functionality from interface out to the core. 
Avoid horizontal, component-only task boundaries. 
-->

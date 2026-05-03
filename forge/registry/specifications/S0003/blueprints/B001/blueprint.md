# B001: INTEGRATION & CRISIS MANAGEMENT

## 1. OBJECTIVE
- INTENT: Formalize the protocols for integrating validated code and provide structured recovery for implementation blockers.
- GOAL: Transition from brittle CLI-led integration to resilient, Furnace-led autonomous integration using semantic patching.

## 2. TECHNICAL DESIGN

### 2.1 Architecture Overview
- **SEMANTIC INTEGRATION:** Implementation of the `forge merge` engine using RFC 6902 (JSON Patch) to autonomously resolve `manifest.json` conflicts.
- **REGISTRY INTEGRITY & SELF-HEALING:** A dedicated validation layer to detect circular dependencies (deadlocks) and missing task pointers.
- **WORKSPACE HYGIENE:** Automated "Orphaned Task Sweeper" to prune workspace data not linked to active Registry tasks.
- **CRISIS STATE MACHINE:** Centralized handling of STUCK and DEAD-LETTER statuses, ensuring failures trigger a strategic architectural review.
- **OBSERVABILITY:** Asynchronous "Facility Heartbeat" and streamed audit log processing to support industrial-scale pulses.

### 2.2 Interface Contracts (RE-29)
- `SemanticMergeEngine::resolve(base, local, remote) -> Result<Json>`: RFC 6902 based conflict resolution.
- `DependencyValidator::detect_cycles(graph) -> Result<()>`: DFS-based circular deadlock detection.
- `AuditStreamer::read(pulse_id) -> impl Stream<Item = AuditEntry>`: memory-efficient log processing.

### 2.3 I/O Boundary & Trait Abstractions (RE-51, RE-52)
- `git2` / shell `Command` for merge operations: Trait: `GitIntegrator` | Real impl: `git_ops.rs` | Test double: `MockGitIntegrator`
- Registry Serialization: Trait: `RegistryStore` | Real impl: `json_store.rs` | Test double: `MockRegistryStore`

### 2.4 Provable Properties (Invariants)
- P-1 (Integration Order): No task SHALL be merged into the main branch until 100% of its dependencies are already COMPLETED.
- P-2 (Semantic Integrity): Every autonomous merge of Registry JSON files MUST result in a valid structure adhering to the canonical schema.
- P-3 (Zero Orphanage): Every successfully merged task SHALL result in the total deletion of its associated Git Worktree and ephemeral workspace.

### 2.5 External Dependencies (RE-35)
- `json-patch`: required for semantic merging (approved per S0014).
- `git2`: existing approved dependency.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- **Semantic Conflict:** GIVEN a conflict in `manifest.json` that is logically irreconcilable (e.g. concurrent deletion of the same node), THEN the system SHALL halt for manual resolution.
- **Circular Deadlock:** GIVEN a Registry circular dependency, WHEN the Governor polls for work, THEN the system SHALL detect the stall and notify the Director.
- **Large Log Streaming:** GIVEN a 50MB audit log, WHEN read by the system, THEN memory usage SHALL remain constant (demonstrating streaming buffers).

## 4. SUCCESS CRITERIA
- RE-20 Compliance: 100% of tasks merged according to their defined topological order.
- Semantic Autonomy: ≥90% of `manifest.json` conflicts resolved autonomously.
- Workspace Hygiene: 0 untracked files or orphaned worktrees remain after integrated merge.

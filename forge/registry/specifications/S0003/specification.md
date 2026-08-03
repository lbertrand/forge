# S0003: INTEGRATION & CRISIS MANAGEMENT

## 1. STATEMENT OF INTENT
- INTENT: Formalize the protocols for integrating validated code into the main branch and define recovery mechanisms for blocked or logically impossible tasks.
- GOAL: Transition from brittle CLI-led integration to resilient, Furnace-led autonomous integration using semantic patching.
- GOAL: Provide structured escalation paths for implementation failures and facility-level stalls.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 Task Integration (Merge)
- Event-driven: When the Director issues the merge command, the system SHALL integrate all tasks marked APPROVED into the main branch.
- Ubiquitous: The system SHALL perform merges in the correct order dictated by task dependencies.
- Ubiquitous: The system SHALL execute a final Registry Integrity Check before performing a merge.
- Ubiquitous: The system SHALL prune the associated Git Worktrees after a successful merge.
- Event-driven: When a merge conflict occurs in `manifest.json`, the system SHALL resolve the conflict using Semantic Merge logic (RFC 6902 JSON Patch).
- Event-driven: When a merge conflict occurs in source code, the system SHALL halt and spawn a Manual Conflict Resolution session.

### 2.2 Crisis Management (STUCK)
- Event-driven: When a task fails the TDD pulse three times, the system SHALL transition the task to STUCK status.
- Event-driven: When a task is STUCK, the system SHALL generate a Crisis Dashboard Failure Report and initiate a Crisis Dialogue with the Planner.

### 2.3 Logical Blockers (DEAD-LETTER)
- Event-driven: When a task is determined to be logically impossible, the system SHALL transition the task to DEAD-LETTER status.
- Event-driven: When a task is DEAD-LETTER, the system SHALL mandate a Blueprint Revision by the Planner.
- State-driven: While a task is in DEAD-LETTER status, the system SHALL prohibit further implementation attempts until the Blueprint is updated and approved.

### 2.4 The Facility Governor (Orchestration & Observability)
- State-driven: While the Governor is active, the system SHALL prompt the Director for confirmation before starting the next available task pulse.
- State-driven: While the Governor is active and no READY or REVIEW tasks are found, the system SHALL enter a Facility Heartbeat state.
- Ubiquitous: The system SHALL detect Circular Deadlocks in the Registry dependency graph and notify the Director immediately.
- Ubiquitous: The system SHALL stream Audit Logs asynchronously to prevent UI blocking during large pulses.
- Event-driven: When the Governor updates a task status in the Registry JSON, the system SHALL automatically commit the change to Git.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- State Drift: GIVEN a partial merge failure, WHEN a merge operation succeeds for source code but fails for Registry JSON, THEN the system SHALL halt and mandate manual reconciliation to prevent state drift.
- Semantic Conflict: GIVEN a conflict in `manifest.json` that is logically irreconcilable by JSON Patch (e.g. concurrent deletion/modification of the same leaf), THEN the system SHALL halt for manual resolution.
- Circular Deadlock: GIVEN a Registry circular dependency, WHEN the system polls for ready work, THEN the system SHALL detect the stall and notify the Director with a graph trace.
- Integrity Breach: GIVEN a manual modification in the main branch during an autonomous merge, THEN the system SHALL abort the merge and verify Registry integrity.

### 3.2 Provable Properties (Invariants)
- Ubiquitous: P-1 (Integration Order): No task SHALL be merged until all its dependencies are already COMPLETED in the main branch.
- Ubiquitous: P-2 (State Reconcilability): Every semantic merge of Registry JSON files SHALL result in a valid, parsable JSON structure adhering to the canonical schema.
- Ubiquitous: P-3 (Pruning Guarantee): Every successfully merged task SHALL result in the total deletion of its associated Git Worktree and ephemeral workspace.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Automatic resolution of source code merge conflicts (Reserved for manual Director intervention).
- Non-Goal: Parallel merging of non-dependent tasks (The facility uses sequential integration to maintain a stable main branch).
- Non-Goal: Real-time conflict avoidance during implementation (Addressed via workspace isolation).

### 4.2 Technical Constraints (RE-35)
- `git2` crate: existing dependency, no new approval needed.
- `json-patch` crate: required for semantic merging (approved per S0014).
- Shell `git` commands for complex merge operations: existing usage.

### 4.3 Alternative Exploration
- Path A: Squash-and-Merge — Discarded: violates traceability mandate (RE-13); granular history required.
- Path B: Ordered Sequential Merge (Selected) — Rationale: maintains 1:1 mapping between commits and Task IDs.

### 4.4 Identifier Format Deviations (RE-49/RE-50)
- Grandfathered: Tasks `T05a`, `T06a`, `T06b` predate strict RE-49/RE-50 enforcement and use non-conforming suffixed IDs. Retroactive renumbering is intentionally out of scope: no commits reference these suffixed IDs directly, but renumbering would still require shifting every subsequent task ID and its `depends_on`/`blocks` cross-references for no traceability benefit. New tasks MUST use strict 2-digit `Tzz` IDs.

## 5. SUCCESS CRITERIA
- RE-20 Compliance: 100% of tasks are merged according to their defined dependencies.
- Crisis Resolution: 100% of STUCK or DEAD-LETTER tasks are successfully escalated to the Planning phase.
- Semantic Autonomy: ≥90% of `manifest.json` conflicts are resolved autonomously without manual intervention.
- Workspace Hygiene: 0 untracked files or orphaned worktrees remain after a successful integrated merge.

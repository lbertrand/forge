# S0003: INTEGRATION & CRISIS MANAGEMENT

## 1. STATEMENT OF INTENT
- INTENT: Formalize the protocols for integrating validated code into the main branch and define recovery mechanisms for blocked or logically impossible tasks.
- GOAL: Ensure architectural integrity through ordered integration and provide structured escalation paths for implementation failures.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 Task Integration (Merge)
- Event-driven: When the Director issues the merge command, the system SHALL integrate all tasks marked APPROVED into the main branch.
- Ubiquitous: The system SHALL perform merges in the correct order dictated by task dependencies.
- Ubiquitous: The system SHALL execute a final Registry Integrity Check before performing a merge.
- Ubiquitous: The system SHALL prune the associated Git Worktrees after a successful merge.
- Event-driven: When a merge conflict occurs in Registry JSON files, the system SHALL attempt an autonomous Semantic Merge.
- Event-driven: When a merge conflict occurs in source code, the system SHALL halt and spawn a Manual Conflict Resolution session.

### 2.2 Crisis Management (STUCK)
- Event-driven: When a task fails the TDD pulse three times, the system SHALL transition the task to STUCK status.
- Event-driven: When a task is STUCK, the system SHALL generate a Crisis Dashboard Failure Report and initiate a Crisis Dialogue with the Planner.

### 2.3 Logical Blockers (DEAD-LETTER)
- Event-driven: When a task is determined to be logically impossible, the system SHALL transition the task to DEAD-LETTER status.
- Event-driven: When a task is DEAD-LETTER, the system SHALL mandate a Blueprint Revision by the Planner.
- State-driven: While a task is in DEAD-LETTER status, the system SHALL prohibit further implementation attempts until the Blueprint is updated and approved.

### 2.4 The Facility Governor (Industrial Autonomy)
- State-driven: While the Governor is in continuous mode, the system SHALL execute the next available task pulse without human confirmation.
- State-driven: While the Governor is active and no READY or REVIEW tasks are found, the system SHALL enter a Facility Heartbeat state.
- Event-driven: When the Governor updates a task status in the Registry JSON, the system SHALL automatically commit the change to Git.

## 3. VERIFICATION-FIRST DESIGN (RE-18)

### 3.1 Edge Case Catalog
- State Drift: GIVEN a partial merge failure, WHEN a merge operation succeeds for source code but fails for Registry JSON, THEN the system SHALL halt and mandate manual reconciliation to prevent state drift.
- Dashboard Overflow: GIVEN a Crisis Dashboard overflow, WHEN a task with massive logs causes failure or truncation, THEN the system SHALL preserve the final 50 lines of each agent log to ensure critical context.
- Circular Deadlock: GIVEN a Registry circular dependency, WHEN the system polls for ready work, THEN the system SHALL detect the stall and notify the Director.
- Integrity Breach: GIVEN a manual modification in the main branch during an autonomous merge, THEN the system SHALL abort the merge and verify Registry integrity.

### 3.2 Provable Properties (Invariants)
- P-1 (Integration Order): No task SHALL be merged until all its dependencies are already COMPLETED in the main branch.
- P-2 (State Reconcilability): Every semantic merge of Registry JSON files SHALL result in a valid, parsable JSON structure adhering to the canonical schema.
- P-3 (Pruning Guarantee): Every successfully merged task SHALL result in the total deletion of its associated Git Worktree and ephemeral workspace.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Automatic resolution of source code merge conflicts (Reserved for manual Director intervention).
- Non-Goal: Parallel merging of non-dependent tasks (The facility uses sequential integration to maintain a stable main branch).
- Non-Goal: Real-time conflict avoidance during implementation (Addressed via workspace isolation).

### 4.2 Technical Core (Technology Stack)
- **VCS:** Git (via `git2` and shell commands for complex merges).
- **Integration Logic:** Topological sort based on Task dependency metadata.
- **Crisis Reporting:** Crisis Dashboard generated from `forge/.runtime/audit/` logs.

### 4.3 Alternative Exploration (Divergent Thinking)
- **Path A: Squash-and-Merge (Discarded):** Collapsing all task history into a single commit. 
    - *Rationale:* Violates the "Traceability" mandate (RE-11); granular history is required for auditability.
- **Path B: Ordered Sequential Merge (Selected):** Preserving individual task commits and ensuring dependency order. 
    - *Rationale:* Maintains 1:1 mapping between commits and Task IDs, ensuring high-fidelity audit trails.

## 5. SUCCESS CRITERIA
- RE-18 Compliance: 100% of tasks are merged according to their defined dependencies.
- Crisis Resolution: 100% of STUCK or DEAD-LETTER tasks are successfully escalated to the Planning phase.
- Workspace Hygiene: 0 untracked files or orphaned worktrees remain after a successful integrated merge.

# S0003: INTEGRATION & CRISIS MANAGEMENT
Status: IMPLEMENTATION
## 1. STATEMENT OF INTENT
This specification defines the protocols for integrating validated code into the main codebase and the recovery mechanisms for tasks that encounter technical or logical blockers. It ensures that the facility can gracefully handle failures and maintain a clean repository state.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 Task Integration (Merge)
- **Ubiquitous:** When the Director issues the `merge` command, the system shall integrate all tasks marked `READY FOR MERGE` into the `main` branch.
- **Ubiquitous:** The system shall perform merges in the correct order dictated by task dependencies.
- **Ubiquitous:** (RE-26) Before performing a merge, the system shall execute a final **Registry Integrity Check** to ensure all dependencies of the target task are COMPLETED in the `main` branch.
- **Ubiquitous:** (RE-27) The system shall perform integrations using a **Merge Commit** that includes the Task ID and a brief summary of requirements satisfied.
- **Ubiquitous:** The system shall prune the associated Git Worktrees after a successful merge.
- **Ubiquitous:** (RE-29) The system shall only prune a workspace after verifying that the merge was successfully verified in `main` and no untracked files remain.
- **Ubiquitous:** (RE-32) When a merge conflict occurs in Registry JSON files, the system shall attempt an autonomous **Semantic Merge** (reconciling findings, context, and memory) or delegate resolution to a specialized Auditor/Smith sub-agent.
- **Ubiquitous:** When a merge conflict occurs in source code, the system shall halt and spawn a Manual Conflict Resolution session (Chief).

### 2.2 Crisis Management (STUCK)
- **Ubiquitous:** When a task fails the TDD pulse three times, the system shall transition the task to `STUCK` status.
- **Ubiquitous:** (RE-28) When a task is STUCK, the system shall generate a **Crisis Dashboard** Failure Report (logs, diffs, dependency analysis) and initiate a Crisis Dialogue with the Planner.

### 2.3 Logical Blockers (DEAD-LETTER)
- **Ubiquitous:** When a task is determined to be logically impossible, the system shall transition the task to `DEAD-LETTER` status.
- **Ubiquitous:** When a task is DEAD-LETTER, the system shall mandate a Blueprint Revision by the Planner.
- **Ubiquitous:** The system shall prohibit further implementation attempts on a DEAD-LETTER task until the Blueprint is updated and approved.

### 2.4 Recursive Feedback
- **Ubiquitous:** The system shall provide a mechanism to escalate any task back to the Planning Phase for architectural reassessment.

### 2.5 The Continuous Governor (Level 4 Autonomy)
- **State-driven:** While the Governor is in `--continuous` mode, the system shall execute the next available task pulse (Implementation or Review) without requiring human confirmation.
- **State-driven:** While the Governor is active and no `READY` or `REVIEW` tasks are found, the system shall enter a **Facility Heartbeat** state, polling the Registry at regular intervals for new work.
- **Event-driven:** When a task transitions to `STUCK` (3 failures), the Governor shall autonomously spawn the **Planner** to perform an architectural review of the Crisis Dashboard.

## 3. TECHNICAL CONSTRAINTS
- **Git Operations:** Use `git merge` and `git worktree remove`.
- **State Sync:** Atomic updates to multiple JSON files using file locks.

## 4. SUCCESS CRITERIA
- 100% of approved tasks are merged without conflicts.
- Worktrees are pruned immediately after verified merge.
- STUCK and DEAD-LETTER statuses are correctly applied and trigger the appropriate escalation sessions.

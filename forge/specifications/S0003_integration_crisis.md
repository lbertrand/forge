# S0003: INTEGRATION & CRISIS MANAGEMENT
Status: APPROVED
## 1. STATEMENT OF INTENT
This specification defines the protocols for integrating validated code into the main codebase and the recovery mechanisms for tasks that encounter technical or logical blockers. It ensures that the facility can gracefully handle failures and maintain a clean repository state.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 Task Integration (Merge)
- Ubiquitous: When the Director issues the `merge` command, the system shall integrate all tasks marked `READY FOR MERGE` into the `main` branch.
- Ubiquitous: The system shall perform merges in the correct order dictated by task dependencies.
- Ubiquitous: The system shall prune the associated Git Worktrees after a successful merge.
- **Ubiquitous:** The **Registry (JSON) shall be the Primary State**. The Specifications (Markdown) shall be rendered/updated from the Registry to ensure consistency.
- Ubiquitous: When a merge conflict occurs, the system shall halt and spawn a Manual Conflict Resolution session (Chief).

### 2.2 Crisis Management (STUCK)
- Ubiquitous: When a task fails the TDD pulse three times, the system shall transition the task to `STUCK` status.
- Ubiquitous: When a task is STUCK, the system shall initiate a Crisis Dialogue with the Planner to evaluate technical blockers.
- Ubiquitous: The system shall automatically inject a comprehensive Failure Report (logs, diffs, context) into the Planner's primary prompt or `.goosehints`.

### 2.3 Logical Blockers (DEAD-LETTER)
- Ubiquitous: When a task is determined to be logically impossible, the system shall transition the task to `DEAD-LETTER` status.
- Ubiquitous: When a task is DEAD-LETTER, the system shall mandate a Blueprint Revision by the Planner.
- Ubiquitous: The system shall prohibit further implementation attempts on a DEAD-LETTER task until the Blueprint is updated and approved.

### 2.4 Recursive Feedback
- Ubiquitous: The system shall provide a mechanism to escalate any task back to the Planning Phase for architectural reassessment.

## 3. TECHNICAL CONSTRAINTS
- **Git Operations:** Use `git merge` (fast-forward where possible) and `git worktree remove`.
- **State Sync:** Atomic updates to multiple JSON files using file locks.

## 4. SUCCESS CRITERIA
- 100% of approved tasks are merged without conflicts.
- Worktrees are pruned immediately after merge.
- STUCK and DEAD-LETTER statuses are correctly applied and trigger the appropriate escalation sessions.

# S0003: INTEGRATION & CRISIS MANAGEMENT
Status: IMPLEMENTATION
## 1. STATEMENT OF INTENT
This specification defines the protocols for integrating validated code into the main codebase and the recovery mechanisms for tasks that encounter technical or logical blockers.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 Task Integration (Merge)
- Event-driven: When the Director issues the `merge` command, the system shall integrate all tasks marked `APPROVED` into the `main` branch (RE-18).
- Ubiquitous: The system shall perform merges in the correct order dictated by task dependencies.
- Ubiquitous: The system shall execute a final **Registry Integrity Check** before performing a merge to ensure all dependencies are COMPLETED in the `main` branch.
- Ubiquitous: The system shall prune the associated Git Worktrees after a successful merge (RE-7).
- Event-driven: When a merge conflict occurs in Registry JSON files, the system shall attempt an autonomous **Semantic Merge** (reconciling findings, context, and memory).
- Event-driven: When a merge conflict occurs in source code, the system shall halt and spawn a Manual Conflict Resolution session (Chief).

### 2.2 Crisis Management (STUCK)
- Event-driven: When a task fails the TDD pulse three times, the system shall transition the task to `STUCK` status.
- Event-driven: When a task is STUCK, the system shall generate a **Crisis Dashboard** Failure Report (logs, diffs, dependency analysis) and initiate a Crisis Dialogue with the Planner.

### 2.3 Logical Blockers (DEAD-LETTER)
- Event-driven: When a task is determined to be logically impossible, the system shall transition the task to `DEAD-LETTER` status.
- Event-driven: When a task is DEAD-LETTER, the system shall mandate a Blueprint Revision by the Planner.
- State-driven: While a task is in DEAD-LETTER status, the system shall prohibit further implementation attempts until the Blueprint is updated and approved.

### 2.4 Recursive Feedback
- Ubiquitous: The system shall provide a mechanism to escalate any task back to the Planning Phase for architectural reassessment.

### 2.5 The Facility Governor (Industrial Autonomy)
- State-driven: While the Governor is in `--continuous` mode, the system shall execute the next available task pulse (Implementation or Review) without requiring human confirmation (RE-21, RE-23).
- State-driven: While the Governor is active and no `READY` or `REVIEW` tasks are found, the system shall enter a **Facility Heartbeat** state, polling the Registry at regular intervals for new work.
- Event-driven: When the Governor updates a task status in the Registry JSON, the system shall automatically commit the change to Git to ensure traceability and prevent local state drift (B0003-T15).
- Event-driven: When a task transitions to `STUCK`, the Governor shall autonomously spawn the **Planner** to perform an architectural review of the Crisis Dashboard.

### 2.6 Shared Industrial Services (Consolidated from S0004)
- Ubiquitous: The facility shall centralize core orchestration services (Logging, Timestamping, Error Handling) into `forge-core` to ensure consistent industrial reporting across all phases (Vision, Plan, Work, Review).
- Ubiquitous: The system shall provide a standardized **Subagent Spawning Interface** accessible to all facility commands and the Furnace, ensuring robust recipe loading and persona preservation (B0003-T16).
- Ubiquitous: The system shall formalize **Task State Machine** transitions within `forge-core`, ensuring that status updates are validated against industrial protocols before being persisted.
- Ubiquitous: Common Git operations used across the facility (Merging, Diffing, Worktree management) shall be abstracted into shared utilities within `forge-core`.

### 2.7 Priority-Driven Orchestration (Emergency Escalation)
- Ubiquitous: The system shall support a 'priority' metadata field for Tasks to allow for non-sequential execution when critical fixes are identified.
- State-driven: The Facility Governor shall select the task with the highest priority from the pool of 'READY' tasks.
- Event-driven: When an agent identifies 'Critical Operational Friction' (e.g., a protocol blocker), the system shall support the immediate insertion of a high-priority task into the implementation pipeline (B0003-T17).

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- **Partial Merge Failure:** A merge operation succeeds for the source code but fails for the Registry JSON, leading to state drift.
- **Semantic Conflict:** Two agents update the same task's `findings` or `memory` field with contradictory information, causing a JSON merge conflict.
- **Crisis Dashboard Overflow:** A task with massive logs or diffs (e.g., thousands of lines) causing the Crisis Dashboard generation to fail or truncate critical context.
- **Governor Deadlock:** A circular dependency in the Registry preventing any task from ever becoming `READY`.
- **Integrity Breach during Merge:** A manual modification to the `main` branch occurring during the autonomous `merge` pulse.

### 3.2 Provable Properties (Invariants)
- **Integration Order:** No task shall be merged until all its dependencies (upstream tasks) are already COMPLETED in the `main` branch.
- **State Reconcilability:** Every semantic merge of Registry JSON files shall result in a valid, parsable JSON structure that preserves all unique findings and lessons.
- **Traceable Recovery:** Every transition to STUCK or DEAD-LETTER shall be accompanied by a unique Crisis Dashboard ID linked to the task's history.
- **Pruning Guarantee:** Every successfully merged task shall result in the immediate and total deletion of its associated Git Worktree and temporary workspace artifacts.

## 4. TECHNICAL CONSTRAINTS
- **Git Operations:** Use `git merge` and `git worktree remove`.
- **State Sync:** Atomic updates to multiple JSON files using file locks.

## 4. SUCCESS CRITERIA
- 100% of approved tasks are merged without conflicts.
- Worktrees are pruned immediately after verified merge.
- STUCK and DEAD-LETTER statuses trigger the appropriate escalation sessions.

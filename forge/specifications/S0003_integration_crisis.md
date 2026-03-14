# S0003: INTEGRATION & CRISIS MANAGEMENT
Status: IMPLEMENTATION

## 1. STATEMENT OF INTENT
- INTENT: Define protocols for integrating validated code and recovery mechanisms for blocked tasks.
- SCOPE: Formalize merge process, crisis handling (STUCK status), and architectural feedback loops.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 Task Integration (Merge)
- Event-driven: When the Director issues the merge command, the system shall integrate all tasks marked APPROVED into the main branch (RE-18).
- Ubiquitous: The system shall perform merges in the correct order dictated by task dependencies.
- Ubiquitous: The system shall execute a final Registry Integrity Check before performing a merge.
- Ubiquitous: The system shall prune the associated Git Worktrees after a successful merge (RE-7).
- Event-driven: When a merge conflict occurs in Registry JSON files, the system shall attempt an autonomous Semantic Merge.
- Event-driven: When a merge conflict occurs in source code, the system shall halt and spawn a Manual Conflict Resolution session.

### 2.2 Crisis Management (STUCK)
- Event-driven: When a task fails the TDD pulse three times, the system shall transition the task to STUCK status.
- Event-driven: When a task is STUCK, the system shall generate a Crisis Dashboard Failure Report and initiate a Crisis Dialogue with the Planner.

### 2.3 Logical Blockers (DEAD-LETTER)
- Event-driven: When a task is determined to be logically impossible, the system shall transition the task to DEAD-LETTER status.
- Event-driven: When a task is DEAD-LETTER, the system shall mandate a Blueprint Revision by the Planner.
- State-driven: While a task is in DEAD-LETTER status, the system shall prohibit further implementation attempts until the Blueprint is updated and approved.

### 2.4 Recursive Feedback
- Ubiquitous: The system shall provide a mechanism to escalate any task back to the Planning Phase for architectural reassessment.

### 2.5 The Facility Governor (Industrial Autonomy)
- State-driven: While the Governor is in continuous mode, the system shall execute the next available task pulse without human confirmation.
- State-driven: While the Governor is active and no READY or REVIEW tasks are found, the system shall enter a Facility Heartbeat state.
- Event-driven: When the Governor updates a task status in the Registry JSON, the system shall automatically commit the change to Git.
- Event-driven: When a task transitions to STUCK, the Governor shall autonomously spawn the Planner.

### 2.6 Shared Industrial Services
- Ubiquitous: The facility shall centralize core orchestration services into forge-core.
- Ubiquitous: The system shall formalize Task State Machine transitions within forge-core.
- Ubiquitous: Common Git operations used across the facility shall be abstracted into shared utilities within forge-core.

### 2.7 Priority-Driven Orchestration (Emergency Escalation)
- Ubiquitous: The system shall support a priority metadata field for Tasks.
- State-driven: The Facility Governor shall select the task with the highest priority from the pool of READY tasks.
- Event-driven: When an agent identifies Critical Operational Friction, the system shall support the immediate insertion of a high-priority task.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- State Drift: GIVEN a partial merge failure, WHEN a merge operation succeeds for source code but fails for Registry JSON, THEN the system SHALL handle state drift.
- Semantic Conflict: GIVEN a semantic conflict, WHEN two agents update the same task's findings with contradictory information, THEN the system SHALL reconcile the JSON merge conflict.
- Dashboard Overflow: GIVEN a Crisis Dashboard overflow, WHEN a task with massive logs causes failure or truncation, THEN the system SHALL ensure critical context is preserved.
- Circular Deadlock: GIVEN a Governor deadlock, WHEN a circular dependency in the Registry prevents any task from becoming READY, THEN the system SHALL detect the deadlock.
- Integrity Breach: GIVEN an integrity breach during merge, WHEN a manual modification occurs in the main branch during an autonomous merge, THEN the system SHALL maintain registry integrity.

### 3.2 Provable Properties (Invariants)
- P-1 (Integration Order): No task shall be merged until all its dependencies are already COMPLETED in the main branch.
- P-2 (State Reconcilability): Every semantic merge of Registry JSON files shall result in a valid, parsable JSON structure.
- P-3 (Traceable Recovery): Every transition to STUCK or DEAD-LETTER shall be accompanied by a unique Crisis Dashboard ID.
- P-4 (Pruning Guarantee): Every successfully merged task shall result in the immediate and total deletion of its associated Git Worktree and temporary workspace artifacts.

## 4. SUCCESS CRITERIA
- Conflict-Free Merges: 100% of approved tasks are merged without conflicts.
- Workspace Hygiene: Worktrees are pruned immediately after verified merge.
- Escalation Efficacy: STUCK and DEAD-LETTER statuses trigger the appropriate escalation sessions.

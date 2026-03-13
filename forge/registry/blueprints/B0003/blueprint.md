# B0003: INTEGRATION & CRISIS MANAGEMENT
Status: IMPLEMENTATION

## 1. OBJECTIVE
This blueprint defines the finalization and error-handling layers of Forge. It provides the logic for merging validated work into the main branch and the escalation paths for when the automated factory encounters a blocker, supporting the requirements of Specification S0003.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
The system implements a robust integration and crisis management layer consisting of:
- **Integration Engine:** This component traverses the task dependency graph, executes atomic `git merge` operations for tasks in `APPROVED` status, and performs automated worktree and branch pruning.
- **Crisis Management State Machine:** Manages the transition of tasks from `RUNNING` to `STUCK` or `DEAD-LETTER` based on failure counters and agent reports. It generates a `CrisisDashboard` to capture the exact state of any failure for Director review.
- **Registry-First Protocol:** Ensures the Registry JSON remains the primary source of truth for the entire facility. Markdown specifications and blueprints are treated as generated views of this underlying state.
- **Audit & Archiving:** Automates the movement of transient audit logs, crisis dashboards, and post-pulse reflections to blueprint-linked archives upon successful task completion.

### 2.2 Provable Properties (Invariants)
- **P-1 (Status Monotonicity)**: The system shall ensure a task's status only transitions forward through the lifecycle, except when explicitly reset for RE-PLAN.
- **P-2 (Registry Primacy)**: The system shall ensure that no Markdown file update can occur without a corresponding and successful Registry JSON update.

### 2.3 External Dependencies
- `git`: Used for worktree management, branch merging, and atomic commits of registry state transitions.
- `serde_json`: Used for the serialization and deserialization of the Registry and Crisis Dashboards.

## 3. BDD SCENARIOS (RE-31)
- **Atomic Merge Failure:** GIVEN a successful `git merge` WHEN the subsequent Registry JSON update fails THEN the system SHALL roll back the git merge or mark the task as `STUCK` to ensure cross-system consistency.
- **Log Archival Resilience:** GIVEN a task integration is complete WHEN moving the `audit.log` to the archives fails (e.g., due to disk space) THEN the system SHALL retain the log in the active directory and alert the Director.
- **Concurrent Audit Access:** GIVEN multiple parallel agents attempting to write to the unified `forge/audit.log` THEN the system SHALL use a file-level append lock to ensure no entries are interleaved or lost.

## 4. SUCCESS CRITERIA
- The `forge merge` command reliably integrates `APPROVED` tasks and prunes associated workspaces without data loss.
- All task failures result in a populated Crisis Dashboard that captures sufficient context for manual intervention.
- The Registry JSON remains the authoritative and consistent state of the facility at all times.
- Audit logs and reflections are correctly archived and linked to their respective blueprints upon completion.

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0003-T01 | Implement forge merge command | COMPLETED |
| B0003-T02 | Implement Worktree pruning safety | COMPLETED |
| B0003-T03 | Implement Crisis Dashboard (STUCK) | COMPLETED |
| B0003-T04 | Implement DEAD-LETTER escalation path | COMPLETED |
| B0003-T05a | Enforce Registry-First state protocol | COMPLETED |
| B0003-T06a | Implement Blueprint-linked Audit Archiving | COMPLETED |
| B0003-T06b | Implement automated archive retention pruning | COMPLETED |
| B0003-T07 | Implement Project Phase transition tool | READY |
| B0003-T08 | Implement --continuous mode for non-interactive operation | COMPLETED |
| B0003-T09 | Implement automated Git commits for Registry status transitions | COMPLETED |
| B0003-T10 | Implement facility_run_gates Furnace Tool | READY |
| B0003-T11 | Implement facility_get_ready_tasks Furnace Tool | READY |
| B0003-T12 | Implement facility_sync_registry Furnace Tool | READY |
| B0003-T13 | Implement facility_merge_task Furnace Tool | READY |
| B0003-T14 | Implement Registry Integrity & Self-Healing | PENDING |
| B0003-T15 | Harden Observability & Audit Visibility | READY |
| B0003-T16 | Address Tiered Coverage Protocol compliance | COMPLETED |

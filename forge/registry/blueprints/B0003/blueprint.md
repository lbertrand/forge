# B0003: INTEGRATION & CRISIS MANAGEMENT
Status: IMPLEMENTATION

## 1. ARCHITECTURAL ROLE
This blueprint defines the finalization and error-handling layers of Forge. It provides the logic for merging validated work into the main branch and the escalation paths for when the automated factory encounters a blocker.

## 2. VERIFICATION-FIRST DESIGN

### 2.1 Edge Case Catalog
- **Partial Merge Integrity:** A merge operation integrates source code but fails to update the Registry.
    - **GIVEN** a task is in `APPROVED` status,
    - **WHEN** the `forge merge` command executes the `git merge` successfully but fails to write the Registry JSON,
    - **THEN** the system SHALL roll back the git merge or mark the task as `STUCK` to ensure consistency.
- **Audit Archive Corruption:** The automated archival of audit logs fails.
    - **GIVEN** a task integration is complete,
    - **WHEN** the system attempts to move the `audit.log` to the reflections directory and fails due to disk space,
    - **THEN** the system SHALL retain the log in the active directory and alert the Director.
- **Concurrent Audit Writes:** 
    - **GIVEN** multiple parallel agents are generating audit entries,
    - **WHEN** they attempt to write to `forge/audit.log` at the same microsecond,
    - **THEN** the system SHALL use a file-level append lock to ensure no entries are interleaved or lost.

### 2.2 Provable Properties (Invariants)
- Ubiquitous: **Merge Finality:** The system shall ensure no task is merged into `main` unless its status is `APPROVED` and its dependencies are `COMPLETED`.
- Ubiquitous: **Atomic Integration:** The system shall ensure the integration of a task (code merge + registry update + worktree pruning) is treated as a single atomic unit of work.
- Ubiquitous: **Traceable Recovery:** The system shall ensure every transition to STUCK is accompanied by a `CrisisDashboard` that captures the exact state of the failure.
- Ubiquitous: **Registry Primacy Invariant:** The system shall ensure no Markdown specification or blueprint view contains information that contradicts the underlying Registry JSON.

## 3. TECHNICAL DESIGN
- Ubiquitous: **Merge Engine:**
 The system shall provide logic to traverse the dependency graph and execute `git merge` for all `READY FOR MERGE` tasks.
- Ubiquitous: **Pruning Logic:** The system shall provide automated removal of Git Worktrees and local branches after successful integration.
- Ubiquitous: **Escalation Logic:** The system shall implement a state machine to transition tasks from `RUNNING` to `STUCK` or `DEAD-LETTER` based on failure counters and agent reports.
- Ubiquitous: **Sync Tool (Registry-First):** The system shall ensure the Registry (JSON) is the **Primary State**. The Markdown Specifications (`Sxxxx`) the system shall treat as **Generated/Rendered Views**.

## 4. DATA STRUCTURES & INTERFACES

### 4.1 Failure Report (Crisis Dashboard)
```json
{
  "task_id": "string",
  "phase": "RED|GREEN|REFACTOR",
  "attempts": "int",
  "error_logs": ["string"],
  "current_diff": "string",
  "dependency_chain": ["string"]
}
```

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

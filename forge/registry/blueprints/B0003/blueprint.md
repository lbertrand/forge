# B0003: INTEGRATION & CRISIS MANAGEMENT
Status: IMPLEMENTATION

## 1. ARCHITECTURAL ROLE
This blueprint defines the finalization and error-handling layers of Forge. It provides the logic for merging validated work into the main branch and the escalation paths for when the automated factory encounters a blocker.

## 2. VERIFICATION-FIRST DESIGN

### 2.1 Edge Case Catalog
- **Partial Merge Integrity:** A merge operation that successfully integrates source code but fails to update the Registry, creating a "Ghost Task" that appears COMPLETED in the code but PENDING in the Registry.
- **Circular Escalation:** A task that is STUCK triggers a Planner session, which results in a Blueprint change that triggers another STUCK task, leading to an infinite loop of architectural rework.
- **Audit Archive Corruption:** The automated archival of audit logs (B0003-T06a) fails due to file system errors, leading to the loss of traceability for a merge.
- **Governor Desync:** The Facility Governor attempts to merge a task that was manually modified in the `main` branch during the integration pulse.
- **Pruning Overreach:** The pruning logic (B0003-T02) accidentally deletes a worktree that is still being accessed by a background agent session.

### 2.2 Provable Properties (Invariants)
- Ubiquitous: **Merge Finality:** The system shall ensure no task is merged into `main` unless its status is `APPROVED` and its dependencies are `COMPLETED`.
- Ubiquitous: **Atomic Integration:** The system shall ensure the integration of a task (code merge + registry update + worktree pruning) is treated as a single atomic unit of work.
- Ubiquitous: **Traceable Recovery:** The system shall ensure every transition to STUCK is accompanied by a `CrisisDashboard` that captures the exact state of the failure.
- Ubiquitous: **Registry Primacy Invariant:** The system shall ensure no Markdown specification or blueprint view contains information that contradicts the underlying Registry JSON.

## 3. TECHNICAL SPECIFICATION
- Ubiquitous: **Merge Engine:** The system shall provide logic to traverse the dependency graph and execute `git merge` for all `READY FOR MERGE` tasks.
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
| B0003-T07 | Implement Project Phase transition tool | PENDING |
| B0003-T08 | Implement --continuous mode for non-interactive operation | COMPLETED |
| B0003-T09 | Implement automated Git commits for Registry status transitions | COMPLETED |
| B0003-T10 | Implement facility_run_gates Furnace Tool | PENDING |
| B0003-T11 | Implement facility_get_ready_tasks Furnace Tool | PENDING |
| B0003-T12 | Implement facility_sync_registry Furnace Tool | PENDING |
| B0003-T13 | Implement facility_merge_task Furnace Tool | PENDING |
| B0003-T14 | Implement Registry Integrity & Self-Healing | PENDING |
| B0003-T15 | Harden Observability & Audit Visibility | PENDING |

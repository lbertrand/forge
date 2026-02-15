# B0003: INTEGRATION & RECOVERY

Status: APPROVED

## 1. ARCHITECTURAL ROLE
This blueprint defines the finalization and error-handling layers of Forge. It provides the logic for merging validated work into the main branch and the escalation paths for when the automated factory encounters a blocker.

## 2. TECHNICAL SPECIFICATION
- **Merge Engine:** Logic to traverse the dependency graph and execute `git merge` for all `READY FOR MERGE` tasks.
    - **Conflict Management:** The `forge merge` command shall detect potential file conflicts. If a conflict occurs, it shall trigger a **Manual Conflict Resolution** mode, spawning a **Chief** session for the user/director to resolve.
- **Pruning Logic:** Automated removal of Git Worktrees and local branches after successful integration.
- **Escalation Logic:** State machine to transition tasks from `RUNNING` to `STUCK` or `DEAD-LETTER` based on failure counters and agent reports.
- Ubiquitous: Context Injection: When a task is `STUCK`, the system shall automatically inject the Failure Report (3.1) into the Planner's primary context (e.g., via `.goosehints`) to ensure full visibility of the failure state.
- **Sync Tool (Registry-First):** The Registry (JSON) is the **Primary State**. The Markdown Specifications (`Sxxxx`) shall be treated as **Generated/Rendered Views**. The sync tool shall regenerate or update the Markdown specs from the Registry state to avoid corruption and ensure consistency.

## 3. DATA STRUCTURES & INTERFACES

### 3.1 Failure Report
```json
{
  "task_id": "string",
  "phase": "RED|GREEN|REFACTOR",
  "attempts": "int",
  "error_log": "string",
  "last_diff": "string",
  "context_snapshot": "string" 
}
```

## 4. EXTERNAL DEPENDENCIES
- `git`: For merging and pruning.

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0003-T01 | Implement forge merge command | PENDING |
| B0003-T02 | Implement Worktree pruning logic | PENDING |
| B0003-T03 | Implement STUCK escalation path | PENDING |
| B0003-T04 | Implement DEAD-LETTER escalation path | PENDING |
| B0003-T05 | Implement Specification sync logic (Registry-First) | PENDING |
| B0003-T06 | Strategic Audit Archiving | PENDING |
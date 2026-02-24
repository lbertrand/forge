# B0003: INTEGRATION & RECOVERY

Status: IMPLEMENTATION

## 1. ARCHITECTURAL ROLE
This blueprint defines the finalization and error-handling layers of Forge. It provides the logic for merging validated work into the main branch and the escalation paths for when the automated factory encounters a blocker.

## 2. TECHNICAL SPECIFICATION
- **Merge Engine:** Logic to traverse the dependency graph and execute `git merge` for all `READY FOR MERGE` tasks.
    - **Conflict Management:** The `forge merge` command shall detect potential file conflicts. If a conflict occurs, it shall trigger a **Manual Conflict Resolution** mode, spawning a **Chief** session for the user/director to resolve.
    - **Integrity Check (RE-26):** Execute a Registry check ensuring all task dependencies are satisfied in `main` before integration.
    - **Merge Metadata (RE-27):** Create merge commits containing satisfying task requirement IDs.
- **Pruning Logic:** Automated removal of Git Worktrees and local branches after successful integration.
    - **Pruning Safety (RE-29):** Verify successful integration and zero untracked files before deletion.
- **Escalation Logic:** State machine to transition tasks from `RUNNING` to `STUCK` or `DEAD-LETTER` based on failure counters and agent reports.
    - **Crisis Dashboard (RE-28):** When a task is `STUCK`, generate a failure dashboard containing history, diffs, and dependency context for the Planner.
- **Sync Tool (Registry-First):** The Registry (JSON) is the **Primary State**. The Markdown Specifications (`Sxxxx`) shall be treated as **Generated/Rendered Views**.

## 3. DATA STRUCTURES & INTERFACES

### 3.1 Failure Report (Crisis Dashboard)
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

## 4. EXTERNAL DEPENDENCIES
- `git`: For merging and pruning.

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0003-T01 | Implement forge merge command | COMPLETED |
| B0003-T02 | Implement Worktree pruning safety | COMPLETED |
| B0003-T03 | Implement Crisis Dashboard (STUCK) | COMPLETED |
| B0003-T04 | Implement DEAD-LETTER escalation path | COMPLETED |
| B0003-T05a | Enforce Registry-First state protocol | COMPLETED |
| B0003-T06a | Implement Blueprint-linked Audit Archiving | COMPLETED |
| B0003-T06b | Implement automated archive retention pruning | APPROVED |
| B0003-T07a | Implement Project Phase transition tool | PENDING |
| B0003-T07b | Implement autonomous Governor activation trigger | PENDING |
| B0003-T08 | Implement Autonomous Conflict Resolution (RE-32) | PENDING |
| B0003-T09 | Implement --continuous mode for non-interactive operation | COMPLETED |
| B0003-T10 | Implement Facility Heartbeat (Idle Polling) | PENDING |
| B0003-T11 | Implement Autonomous Escalation (Governor-to-Planner) | COMPLETED |
| B0003-T12 | Implement Recursive Vision escalation (Planner-to-Analyst) | PENDING |
| B0003-T13 | Harden Observability & Audit Visibility | PENDING |
| B0003-T14 | Agentize the Facility Governor | PENDING |
| B0003-T15 | Implement automated Git commits for Registry status transitions | READY |
| B0003-T16 | Implement Centralized Subagent Spawning and Robust Recipe Loading | PENDING |
| B0003-T17 | Implement Priority-Driven Orchestration and Emergency Escalation | PENDING |
| B0003-T18 | Implement facility_run_gates Furnace Tool | PENDING |
| B0003-T19 | Refactor forge review to Agent Launcher | PENDING |
| B0003-T20 | Implement facility_get_ready_tasks Furnace Tool | PENDING |
| B0003-T21 | Refactor forge vision to Agent Launcher | PENDING |
| B0003-T22 | Refactor forge plan to Agent Launcher | PENDING |
| B0003-T23 | Implement facility_sync_registry Furnace Tool | PENDING |
| B0003-T24 | Refactor forge sync to Agent Launcher | PENDING |
| B0003-T25 | Implement facility_merge_task Furnace Tool | PENDING |
| B0003-T26 | Enable Subagent Feedback and Enforce Foreman Delegation Protocol | PENDING |
| B0003-T27 | Implement Asynchronous Subagent Management | PENDING |
| B0003-T28 | Implement Agent-led HITL Approval Gate | PENDING |
| B0003-T29 | Refactor forge merge to Integrator Launcher | PENDING |
| B0003-T30 | Implement Registry Integrity & Self-Healing | PENDING |
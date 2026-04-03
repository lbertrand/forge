# B0012: PRIORITIZATION IMPLEMENTATION

## 1. OBJECTIVE
- INTENT: Implement the execution priority mechanism defined in S0012.
- SCOPE: Update Manifest data structures and Governor task selection logic.
- GOAL: Allow the Director to control the order of Specification execution via `manifest.json`.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
- DATA MODEL: Update `Manifest` struct in `crates/forge-core/src/registry/manifest.rs` to include `pub production_schedule: Option<Vec<String>>`.
- ORCHESTRATION: Modify `crates/forge-cli/src/commands/work/orchestrator.rs` to sort `READY` tasks based on the `production_schedule` list.
- UI: Update `crates/forge-cli/src/commands/status.rs` to sort Specification display based on the `production_schedule` list.
- INTERACTIVE CLI: Implement `crates/forge-cli/src/commands/priority.rs` to provide an interactive reordering interface for eligible specifications.

### 2.2 Provable Properties (Invariants)
- P-1 (Safety): If a task `T1` depends on `T2`, `T2` MUST still be completed before `T1`, regardless of Specification priority.
- P-2 (Stability): If `production_schedule` is missing, the system behavior must remain unchanged.

### 2.3 External Dependencies
- None.

## 3. BDD SCENARIOS (RE-31)
- Prioritized Execution: GIVEN a manifest with `production_schedule: ["S0012"]`, WHEN `forge work` is run, THEN only tasks from `S0012` should be processed if they are READY.
- Fallback Ordering: GIVEN an empty `production_schedule`, WHEN `forge status` is run, THEN specifications should be listed in their default (alphabetical) order.

## 4. SUCCESS CRITERIA
- Prioritization: Tasks from prioritized specifications are picked up before others.
- Zero Regressions: Standard projects continue to function without a priority list.

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0012-T01 | Update Manifest data structure to include production_schedule | COMPLETED |
| B0012-T02 | Update Governor orchestration to respect production_schedule | COMPLETED |
| B0012-T03 | Update Status command to respect production_schedule in the UI | COMPLETED |
| B0012-T04 | Implement interactive forge priority command with status filtering | COMPLETED |
| B0012-T05 | Verify prioritization via integration test | COMPLETED |
| B0012-T06 | Implement automatic production_schedule pruning in Sync Tool | COMPLETED |
| B0012-T07 | Refactor forge status to provide a high-signal dashboard view | COMPLETED |
| B0012-T08 | Implement improved sync output and automatic status commits | COMPLETED |
| B0012-T09 | Make environment verification respect 'NOT MANDATED' gates | COMPLETED |
| B0012-T10 | Improve code coverage for prioritization and status to meet 95% target | COMPLETED |
| B0012-T11 | Refactor forge review to provide a high-signal dashboard output | COMPLETED |
| B0012-T12 | Formalize and enforce quality gate thresholds (95% coverage, 500 lines) | COMPLETED |
| B0012-T13 | Implement 'Single Truth' status model (remove Markdown status, move locks to manifests) | COMPLETED |

# B0003: INTEGRATION & CRISIS MANAGEMENT
Status: IMPLEMENTATION

## 1. OBJECTIVE
- INTENT: Define finalization and error-handling layers of Forge.
- SCOPE: Implement logic for merging work and escalation paths for blockers.
- GOAL: Support requirements of Specification S0003.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
- INTEGRATION ENGINE: Orchestration in `crates/forge-cli/src/commands/merge/mod.rs`; topological analysis in `crates/forge-core/src/pure/graph_solver/resolver.rs`.
- AGNOSTIC QUALITY GATES: Language-independent orchestration via `manifest.json` module mapping and variable substitution (e.g., `{{module.path}}`). Logic identifies modified files via Git and maps them to manifest modules.
- PRUNING: Automated worktree removal in `crates/forge-core/src/workspace/git.rs`; archival logic in `crates/forge-cli/src/commands/merge/archival.rs`.
- CRISIS STATE MACHINE: Centralized error and retry logic in `crates/forge-cli/src/commands/work/worker/errors.rs`.
- CRISIS DASHBOARD: Diagnostic state capture in `crates/forge-cli/src/commands/work/crisis.rs`.
- REGISTRY-FIRST PROTOCOL: Decomposed JSON I/O in `crates/forge-core/src/registry/`.
- ARCHIVING: Log and pulse preservation in `crates/forge-cli/src/commands/merge/archival.rs` and `crates/forge-core/src/audit.rs`.

### 2.2 Provable Properties (Invariants)
- P-1 (Status Monotonicity): Task status transitions strictly forward through lifecycle.
- P-2 (Registry Primacy): Markdown file updates require successful Registry JSON update.

### 2.3 External Dependencies
- git: Worktree management and branch merging.
- serde_json: Registry and Crisis Dashboard serialization.

## 3. BDD SCENARIOS (RE-31)
- Merge Failure: GIVEN successful git merge, WHEN Registry update fails, THEN system SHALL roll back or mark STUCK.
- Archival Resilience: GIVEN integration complete, WHEN log archival fails, THEN system SHALL retain log and alert Director.
- Concurrent Audit: GIVEN parallel agents active, WHEN writing to audit.log, THEN system SHALL use append lock.

## 4. SUCCESS CRITERIA
- Integration Reliability: forge merge integrates APPROVED tasks without data loss.
- Failure Context: All task failures result in populated Crisis Dashboard.
- Registry Authority: Registry JSON remains authoritative and consistent.
- Audit Archiving: Logs and reflections correctly archived to blueprint folders.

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
| B0003-T10 | Implement facility_run_gates Furnace Tool | IN_PROGRESS |
| B0003-T11 | Implement facility_get_ready_tasks Furnace Tool | READY |
| B0003-T12 | Implement facility_sync_registry Furnace Tool | READY |
| B0003-T13 | Implement facility_merge_task Furnace Tool | READY |
| B0003-T14 | Implement Registry Integrity & Self-Healing | PENDING |
| B0003-T15 | Harden Observability & Audit Visibility | COMPLETED |
| B0003-T16 | Address Tiered Coverage Protocol compliance | COMPLETED |
| B0003-T17 | Refactor Sub-agent Tests for Determinism | READY |
| B0003-T18 | Eliminate Mutation Survivors in Tool Listing | READY |
| B0003-T19 | Stream Audit Log for Efficiency | READY |
| B0003-T20 | Final Compliance Verification for Audit Traceability | READY |
| B0003-T21 | Implement Pulse Heartbeat Mechanism | READY |
| B0003-T22 | Implement Differential Quality Gates for Fast Feedback | READY |

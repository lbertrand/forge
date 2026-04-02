# B0013: INDUSTRIAL FLOW ORCHESTRATION

## 1. OBJECTIVE
Formalize the interaction between autonomous agents, the Facility Governor, and the Director (Human) to ensure continuous production while maintaining high-fidelity governance. Implementation of the `PROPOSED` task status and interactive `PLANNER`/`ANALYST` sessions in the `GOVERNOR`.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
- **Registry Core:** Add `PROPOSED` to the `TaskStatus` enum.
- **Governor Loop:** Modify `crates/forge-cli/src/commands/work/orchestrator.rs` to detect `PROPOSED` status and pause for `Y/n` approval.
- **Agent Spawner:** Modify `crates/forge-cli/src/commands/work/worker/spawner.rs` to support an `interactive` flag. When `true`, the agent inherits the parent TTY and the `-y` flag is omitted.
- **Persona Transitions:** Update all agent specifications (`.md` files) to transition tasks to `PROPOSED` when architectural or quality decisions are required.

### 2.2 Provable Properties (Invariants)
- P-1 (Deterministic Interaction): The Governor SHALL ONLY pause the loop for tasks explicitly marked as `PROPOSED`.
- P-2 (TTY Integrity): No background production agent (Smith, Auditor) SHALL ever inherit the TTY.
- P-3 (Lossless Summary): The `plan_summary` or `ReviewPackage` MUST be persisted in the Pulse State before a task transitions to `PROPOSED`.

### 2.3 External Dependencies
- `dialoguer` or `inquire` (Optional): For the Governor's terminal prompt.

## 3. BDD SCENARIOS (RE-31)
- **Scenario 1:** GIVEN a task in PROPOSED status, WHEN `forge work` is run, THEN the Governor SHALL display the plan summary and prompt for Y/n.
- **Scenario 2:** GIVEN a STUCK task, WHEN the Governor spawns the Planner, THEN the Planner SHALL have an interactive TTY session to resolve the crisis.

## Success Criteria
- 100% of strategic decisions (Vision, Plan, Review) are gated by an explicit human approval.
- Zero "Silent Stops" during complex task transitions.
- All strategic agents (`ANALYST`, `PLANNER`) support interactive back-and-forth dialogue.

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0013-T01 | Implement PROPOSED task status and UI formatting | READY |
| B0013-T02 | Update forge-cli spawner for interactive TTY inheritance | PENDING |
| B0013-T03 | Refine forge-cli orchestrator for sequential flow and HITL gates | PENDING |
| B0013-T04 | Implement persistent interactive loops and scope selection for vision/plan | PENDING |
| B0013-T05 | Standardize agent specifications for PROPOSED status and Director Feedback awareness | PENDING |
| B0013-T06 | Implement Governor Crisis Escalation and Resumption logic | PENDING |

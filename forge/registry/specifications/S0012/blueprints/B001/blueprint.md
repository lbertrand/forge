# B001: INDUSTRIAL FLOW ORCHESTRATION

## 1. OBJECTIVE
Formalize the interaction between autonomous agents, the Facility Governor, and the Director (Human) to ensure continuous production while maintaining high-fidelity governance.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
- **GOVERNOR CORE:** Implementation of the main orchestration loop in `crates/forge-cli/src/commands/work/orchestrator.rs`.
- **PROPOSED STATUS:** Introduce `TaskStatus::Proposed` to the Registry to represent tasks requiring human approval.
- **TTY HANDOVER:** Enhance `spawn_agent` in `spawner.rs` to support `Stdio::inherit()` for strategic agents (Analyst, Planner), allowing direct interactive dialogue.
- **SEQUENTIAL EXECUTION:** Modify the Governor to process **APPROVED** tasks one at a time (computing the effective **READY** state based on blockers), terminating upon task approval to allow for manual integration.

### 2.2 Provable Properties (Invariants)
- P-1 (Human Sovereignty): No status transition to APPROVED SHALL occur without an explicit Director approval record in the task metadata.
- P-2 (Persona Singularity): At most one Governor instance SHALL be active per facility to prevent TTY contention and state corruption.
- P-3 (Handover Integrity): The interactive TTY state MUST be preserved and correctly re-attached to the Governor upon sub-agent pulse conclusion.

## 3. BDD SCENARIOS (RE-31)

### 3.1 Edge Case Catalog
- **Rejection Resumption:** GIVEN a task in **PROPOSED** status, WHEN the Director rejects the proposal (N), THEN the Governor SHALL immediately respawn the preceding agent with the feedback context.
- **Sequential Priority:** GIVEN multiple **APPROVED** tasks, WHEN the Governor initiates the pulse, THEN it SHALL process them strictly sequentially in the order defined by the production schedule.
- **Crisis Recovery:** GIVEN a task observed as **STUCK** or **DEAD-LETTER**, WHEN the Governor detects the failure, THEN it SHALL transition the task to **APPROVED** and initiate a Strategic Crisis Dialogue with the Planner.

## 4. SUCCESS CRITERIA
- RE-33 Compliance: 100% of major state transitions are gated by an explicit human approval.
- Interaction Fidelity: Strategic agents (Analyst, Planner) support full back-and-forth interactive dialogue without TTY loss.
- Velocity: Automated transitions between implementation steps (Smith -> Inspector -> Auditor) occur without human intervention.

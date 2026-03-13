# B0002: FORGE OPERATIONAL AGENTS
Status: VERIFIED

## 1. OBJECTIVE
This blueprint defines the "Operational Swarm" of Forge. It establishes the specialized agent specs and the delegation logic that allows the facility to manufacture software autonomously, codifying the personas and their specific toolsets. It directly supports the autonomy requirements outlined in Specification S0005.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
The facility employs a multi-agent orchestration model where a **Foreman** agent delegates tasks to specialized sub-agents via the Registry.
- **Smith:** Responsible for implementation, file manipulation, and local test execution.
- **Inspector:** Responsible for technical validation, ensuring adherence to specifications and verifying test results.
- **Auditor:** Responsible for governance validation, including static analysis, purity checks, and coverage enforcement.
- **Chief:** Manages the release process, generates diffs, and enforces the Human-in-the-loop (HITL) Gate for all merges.
- **Analyst/Planner:** Manage the higher-level vision-to-task mapping and architectural planning.

The **Delegation Protocol** ensures clear boundaries and state transitions between these roles. **Test Environment Isolation** is enforced via ephemeral ports and isolated workspaces to prevent resource collisions during parallel execution.

### 2.2 Provable Properties (Invariants)
- **P-1 (Adversarial Isolation)**: The system shall ensure that the conversation history of a Smith agent is never visible to the Inspector agent reviewing the same task.
- **P-2 (Resource Boundary)**: The system shall ensure every sub-agent process is terminated upon reaching its configured timeout.

### 2.3 External Dependencies
- `gemini`: The underlying agent execution runtime.
- `cargo test`: Primary test runner for the Rust codebase.
- `tarpaulin`: Coverage tool used to enforce the 100% coverage rule.
- `cargo mutants`: Mutation testing tool used to verify test suite effectiveness.

## 3. BDD SCENARIOS (RE-31)
- **Adversarial Drift Prevention:** GIVEN an Inspector sub-agent is spawned for a task WHEN the context window is assembled by the Foreman THEN it SHALL strictly exclude the conversation history of the Smith agent to ensure objective review.
- **Impurity Detection:** GIVEN a module in `crates/forge-core/src/pure/` WHEN the Auditor executes a purity scan THEN the presence of `std::fs` or `println!` SHALL trigger a protocol violation and reject the change.
- **Resource Starvation Handling:** GIVEN a sub-agent execution that exceeds its configured timeout WHEN the Foreman monitors the process THEN the Foreman SHALL forcibly terminate the sub-agent and mark the pulse as FAILED with a TIMEOUT error.

## 4. SUCCESS CRITERIA
- All specialized agent personas are defined with clear toolsets and operational boundaries.
- The Governor successfully orchestrates multi-agent pulses, transitioning tasks through the full lifecycle.
- Automated enforcement of 100% test coverage and high mutation scores (90%+) is active.
- The Human-in-the-loop (HITL) Gate is successfully integrated into the `forge merge` workflow.

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0002-T01 | Define Foreman spec (Delegation & Versioning) | COMPLETED |
| B0002-T02 | Define Smith spec | COMPLETED |
| B0002-T03 | Implement Facility Governor (Autonomous Orchestration) | COMPLETED |
| B0002-T04 | Define Inspector and Auditor specs | COMPLETED |
| B0002-T05 | Define Chief spec (HITL Gate) | COMPLETED |
| B0002-T06 | Implement forge review command | COMPLETED |
| B0002-T07 | Implement Post-Pulse Reflection logic | COMPLETED |
| B0002-T08 | Implement Analyst Strategic Sync logic | COMPLETED |
| B0002-T09 | Implement forge vision command | COMPLETED |
| B0002-T10 | Implement forge plan command | COMPLETED |
| B0002-T11 | Standardize Test Utilities and implement Adaptive Timeouts (RE-33, RE-34) | COMPLETED |
| B0002-T12 | Integrate Mutation Testing into Auditor Workflow | COMPLETED |

# B0002: FORGE OPERATIONAL AGENTS
Status: VERIFIED

## 1. OBJECTIVE
- INTENT: Define Operational Swarm of Forge.
- SCOPE: Establish specialized agent specs and delegation logic for autonomous manufacturing.
- GOAL: Codify personas and toolsets in support of Specification S0005.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
- MODEL: Multi-agent orchestration with Foreman delegation.
- SMITH: Responsible for implementation and local tests.
- INSPECTOR: Technical validation against specifications.
- AUDITOR: Governance validation including purity and coverage.
- CHIEF: Release process management and HITL gate enforcement.
- ANALYST/PLANNER: Vision-to-task mapping and architectural planning.
- ISOLATION: Enforced via ephemeral ports and isolated workspaces.

### 2.2 Provable Properties (Invariants)
- P-1 (Adversarial Isolation): Smith conversation history never visible to Inspector.
- P-2 (Resource Boundary): Sub-agent process terminated upon reaching configured timeout.

### 2.3 External Dependencies
- gemini: Agent execution runtime.
- cargo test: Primary test runner.
- tarpaulin: Coverage enforcement tool.
- cargo mutants: Mutation testing tool.

## 3. BDD SCENARIOS (RE-31)
- Context Isolation: GIVEN Inspector sub-agent spawned, WHEN context window assembled, THEN history SHALL strictly exclude Smith conversation.
- Impurity Detection: GIVEN module in pure core, WHEN Auditor executes purity scan, THEN presence of side-effecting symbols SHALL trigger violation.
- Resource Starvation: GIVEN sub-agent execution exceeds timeout, WHEN Foreman monitors process, THEN Foreman SHALL forcibly terminate pulse.

## 4. SUCCESS CRITERIA
- Role Definition: Persona toolsets and boundaries clearly defined.
- Orchestration Loop: Governor successfully transitions tasks through lifecycle.
- Quality Thresholds: Automated enforcement of 100% coverage and high mutation scores active.
- HITL Gate: Human approval integrated into forge merge workflow.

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

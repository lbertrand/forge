# B001: FORGE OPERATIONAL AGENTS

## 1. OBJECTIVE
- INTENT: Define Operational Swarm of Forge.
- SCOPE: Establish specialized agent specs and delegation logic for autonomous manufacturing.
- GOAL: Codify personas and toolsets in support of Specification S0005.

## 2. TECHNICAL DESIGN

### 2.1 Architecture Overview (RE-23)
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

### 2.3 External Dependencies (RE-35)
- gemini: Agent execution runtime.
- cargo test: Primary test runner.
- llvm-cov: Coverage enforcement tool.
- cargo mutants: Mutation testing tool.

## 3. BDD SCENARIOS (RE-20)
- Context Isolation: GIVEN Inspector sub-agent spawned, WHEN context window assembled, THEN history SHALL strictly exclude Smith conversation.
- Impurity Detection: GIVEN module in pure core, WHEN Auditor executes purity scan, THEN presence of side-effecting symbols SHALL trigger violation.
- Resource Starvation: GIVEN sub-agent execution exceeds timeout, WHEN Foreman monitors process, THEN Foreman SHALL forcibly terminate pulse.

## 4. SUCCESS CRITERIA
- Role Definition: Persona toolsets and boundaries clearly defined.
- Orchestration Loop: Governor successfully transitions tasks through lifecycle.
- Quality Thresholds: Automated enforcement of 100% coverage and high mutation scores active.
- HITL Gate: Human approval integrated into forge merge workflow.


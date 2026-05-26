# S0019: Autonomous Integration Agent (The Integrator)

## 1. STATEMENT OF INTENT
- INTENT: Define the requirements and architecture for the Integrator swarm agent to autonomously merge approved task branches, resolve conflicts, and run global quality gates.
- SCOPE: Agent-led git merges, automated JSON patch conflict resolution, workspace compilation, global verification run, and post-pulse cleanup.
- GOAL: Automate the final phase of task integration, removing the need for manual 'forge merge' operations by human developers.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Triggering & Activation
- Event-driven: When a task transitions to APPROVED status, the system SHALL spawn the Integrator agent to perform code integration.

### 2.2 Integration & Conflict Resolution
- State-driven: While executing in the integration workspace, the Integrator SHALL execute git merge operations to integrate the task branch into main.
- Unwanted: If a git merge conflict occurs, the Integrator SHALL attempt autonomous conflict resolution or escalate the task to STUCK for human intervention.

### 2.3 Post-Merge Verification
- Ubiquitous: The Integrator SHALL execute the global test suite and quality gates on the merged codebase prior to finalizing status.
- Unwanted: If any verification gate fails after merging, the Integrator SHALL rollback the merge and transition the task back to REWORK_REQUIRED.

### 2.4 Finalization & Cleanup
- Event-driven: When verification succeeds, the Integrator SHALL transition the task to COMPLETED, prune the task worktree, and archive logs.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Clean Integration: GIVEN an approved task with no merge conflicts, WHEN the Integrator runs, THEN it SHALL successfully merge the branch and transition it to COMPLETED.
- Merge Conflict Recovery: GIVEN a task with JSON registry conflicts, WHEN the Integrator runs, THEN it SHALL apply semantic registry patches to resolve the conflict.
- Verification Regression: GIVEN a merged branch that breaks global tests, WHEN the Integrator runs, THEN it SHALL rollback the git merge and set task status to REWORK_REQUIRED.

### 3.2 Provable Properties (Invariants)
- P-1 (Zero Broken Commits): The main branch MUST NEVER contain broken builds or failing quality gates after an integration pulse.
- P-2 (Isolation): The Integrator SHALL NOT alter any active worktrees of other tasks during its merge cycle.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Writing new implementation code to resolve code-level merge conflicts.

### 4.2 Technical Constraints (RE-35)
- `git` binary: Host utility for git operations.
- `cargo` test command: Compilation and gate runner.

### 4.3 Architectural Rationale
- Selected Approach: LLM reasoning agent with specialized tools to execute programmatic merges, resolve conflicts, and run tests.
- Alternatives Considered:
  - **Programmatic CLI merging:** Current state; rejected because it cannot reason about conflicts or dynamically debug test regressions.
- Expected Consequences: Slower integration speed due to reasoning overhead, but higher resilience against conflicts and regressions.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- 100% of APPROVED tasks are merged autonomously without breaking the main branch.

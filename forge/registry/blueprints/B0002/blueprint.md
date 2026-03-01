# B0002: FORGE OPERATIONAL AGENTS

Status: IMPLEMENTATION

## 1. ARCHITECTURAL ROLE
This blueprint defines the "Operational Swarm" of Forge. It establishes the specialized agent recipes and the delegation logic that allows the facility to manufacture software autonomously. It codifies the personas and their specific toolsets.

## 2. VERIFICATION-FIRST DESIGN

### 2.1 Edge Case Catalog
- **Adversarial Drift:** The Inspector or Auditor accidentally gains access to the Smith's conversation history, compromising their objectivity.
- **Context Truncation Failure:** The process of stripping context for the Inspector/Auditor results in a malformed or empty prompt.
- **Recipe Version Collision:** A sub-agent is spawned with a recipe that is incompatible with the project's current protocol version.
- **Resource Starvation:** Too many parallel sub-agents exhausting the host's CPU, memory, or network bandwidth, leading to task timeouts.
- **Impurity Leakage:** The Smith implementation uses a side-effect (e.g., global state) that passes local unit tests but fails in the integrated environment.

### 2.2 Provable Properties (Invariants)
- Ubiquitous: **Objectivity Invariant:** The system shall ensure no reviewing sub-agent receives the conversation history of the implementation sub-agent.
- Ubiquitous: **Purity Invariant:** The system shall ensure any module designated as "Pure Core" does not have any external imports or calls to side-effecting functions.
- Ubiquitous: **Traceability Invariant:** The system shall ensure every sub-agent pulse generates a unique, timestamped entry in the task's `PulseContext`.
- Ubiquitous: **Termination Invariant:** The system shall ensure every sub-agent terminates within its assigned timeout or is forcibly pruned by the Foreman.

## 3. TECHNICAL SPECIFICATION
- Ubiquitous: **Foreman Recipe:** The system shall ensure the Foreman recipe includes tools for `workspace_ops`, `registry_ops`, and `subagent` spawning. The system shall implement the **Delegation Protocol** to verify sub-agent environment readiness.
- Ubiquitous: **Smith Recipe:** The system shall ensure the Smith recipe includes tools for file manipulation, shell access, and test runners.
- Ubiquitous: **Inspector Recipe:** The system shall ensure the Inspector recipe includes tools for reading specifications and executing tests.
- Ubiquitous: **Auditor Recipe:** The system shall ensure the Auditor recipe includes tools for static analysis, linting, and coverage reporting.
    - Ubiquitous: **Coverage Check:** The system shall provide a `coverage_check` tool that parses LCOV/JSON output from `tarpaulin` to enforce the 100% coverage rule.
- Ubiquitous: **Chief Recipe:** The system shall ensure the Chief recipe includes tools for generating diffs and summarizing audit reports. The system shall enforce a **Human-in-the-loop (HITL) Gate** for all merges.
- Ubiquitous: **Test Environment Isolation:** To prevent resource collisions during parallel execution, the system shall mandate:
    - Ubiquitous: **Ephemeral Ports:** The system shall ensure tests use randomized or ephemeral ports (port 0) for network services.
    - Ubiquitous: **Database Isolation:** The system shall ensure every task worktree uses an isolated, ephemeral database instance (e.g., SQLite in-memory or a unique schema name).
    - Ubiquitous: **Resource Allocation:** The system shall ensure the Foreman tracks allocated resources to ensure no two parallel tasks use the same physical resource.

## 3. DATA STRUCTURES & INTERFACES

### 3.1 The Delegation Contract
```json
{
  "task_id": "string",
  "specification_snippet": "string",
  "protocol": "string",
  "workspace_path": "string",
  "recipe_version": "string"
}
```

### 3.2 Review Package
```json
{
  "task_id": "string",
  "git_diff": "string",
  "test_logs": "string",
  "audit_report": {
    "coverage": "float",
    "lint_errors": [],
    "protocol_violations": []
  },
  "hitl_approval_required": true
}
```

## 4. EXTERNAL DEPENDENCIES
- `goose`: The underlying agent runtime.
- Language-specific test runners (e.g., `cargo test`, `pytest`).
- Coverage tools (e.g., `tarpaulin`, `coverage.py`).

## 5. TASK LIST (Optimized for Director Autonomy)

| ID | Title | Status |
|----|-------|--------|
| B0002-T01 | Define Foreman recipe (Delegation & Versioning) | COMPLETED |
| B0002-T02 | Define Smith recipe | COMPLETED |
| B0002-T03 | Implement Facility Governor (Autonomous Orchestration) | COMPLETED |
| B0002-T04 | Define Inspector and Auditor recipes | COMPLETED |
| B0002-T05 | Define Chief recipe (HITL Gate) | COMPLETED |
| B0002-T06 | Implement forge review command | COMPLETED |
| B0002-T07 | Implement Post-Pulse Reflection logic | COMPLETED |
| B0002-T08 | Implement Analyst Strategic Sync logic | COMPLETED |
| B0002-T09 | Implement forge vision command | COMPLETED |
| B0002-T10 | Implement forge plan command | COMPLETED |
| B0002-T11 | Standardize Test Utilities and implement Adaptive Timeouts (RE-33, RE-34) | COMPLETED |
| B0002-T12 | Integrate Mutation Testing into Auditor Workflow | PENDING |
# B0002: FORGE OPERATIONAL AGENTS

Status: VERIFIED

## 1. ARCHITECTURAL ROLE
This blueprint defines the "Operational Swarm" of Forge. It establishes the specialized agent recipes and the delegation logic that allows the facility to manufacture software autonomously. It codifies the personas and their specific toolsets.

## 2. TECHNICAL SPECIFICATION
- **Foreman Recipe:** Shall include tools for `workspace_ops`, `registry_ops`, and `subagent` spawning. Shall implement the **Delegation Protocol** to verify sub-agent environment readiness.
- **Smith Recipe:** Shall include tools for file manipulation, shell access, and test runners.
- **Inspector Recipe:** Shall include tools for reading specifications and executing tests.
- **Auditor Recipe:** Shall include tools for static analysis, linting, and coverage reporting.
    - **Coverage Check:** Shall provide a `coverage_check` tool that parses LCOV/JSON output from `tarpaulin` to enforce the 100% coverage rule.
- **Chief Recipe:** Shall include tools for generating diffs and summarizing audit reports. Shall enforce a **Human-in-the-loop (HITL) Gate** for all merges.
- **Test Environment Isolation:** To prevent resource collisions during parallel execution, the facility shall mandate:
    - **Ephemeral Ports:** Tests must use randomized or ephemeral ports (port 0) for network services.
    - **Database Isolation:** Every task worktree shall use an isolated, ephemeral database instance (e.g., SQLite in-memory or a unique schema name).
    - **Resource Allocation:** The Foreman shall track allocated resources to ensure no two parallel tasks use the same physical resource.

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
# B0004: FACILITY MODULARIZATION
Status: IMPLEMENTATION

## 1. STRATEGIC CONTEXT
The implementation of the Facility Governor and subagent orchestration has resulted in a monolith within `work.rs`. This blueprint executes the decomposition mandated by S0004, extracting shared services and modularizing the orchestrator to ensure long-term maintainability.

## 2. ARCHITECTURAL TARGETS
- **Core Abstraction:** Extract subagent management and industrial logging to `forge-core`.
- **Command Decomposition:** Break `work.rs` into a module directory (`commands/work/mod.rs`, `loop.rs`, `processor.rs`, etc.).
- **State Machine:** Implement a validated `Task::transition` method.
- **Shared Git:** Centralize Git utilities in `forge-core`.

## 3. TASK DECOMPOSITION

### Phase 1: Shared Service Extraction
- [ ] **B0004-T01:** Extract Industrial Logging & Error Handling to `forge-core`.
- [ ] **B0004-T02:** Centralize Subagent Spawning logic in `forge-core`.
- [ ] **B0004-T03:** Implement Task State Machine transitions in `forge-core`.

### Phase 2: Governor Decomposition
- [ ] **B0004-T04:** Decompose `work.rs` implementation into sub-modules.
- [ ] **B0004-T05:** Externalize Governor test suite to `commands/work/tests.rs`.

### Phase 3: Cleanup & Uniformity
- [ ] **B0004-T06:** Refactor `review.rs`, `merge.rs`, and `plan.rs` to use shared services.
- [ ] **B0004-T07:** Standardize Git workflows across all command modules.
- [ ] **B0004-T08:** Implement Directed Autonomy (Task/Blueprint Filtering).
- [ ] **B0004-T09:** Refine Industrial Reporting (Log Filtering & Error Collapsing).

## 4. SUCCESS GATES
- [ ] All tests PASS across the workspace.
- [ ] 100% line coverage maintained (RE-4).
- [ ] `work.rs` main module contains only the high-level pulse loop.

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0004-T01 | Extract Industrial Logging & Error Handling to forge-core | PENDING |
| B0004-T02 | Centralize Subagent Spawning logic in forge-core | PENDING |
| B0004-T03 | Implement Task State Machine transitions in forge-core | PENDING |
| B0004-T04 | Decompose work.rs implementation into sub-modules | PENDING |
| B0004-T05 | Externalize Governor test suite to commands/work/tests.rs | PENDING |
| B0004-T06 | Refactor facility commands to use shared services | PENDING |
| B0004-T07 | Standardize Git workflows across all command modules | PENDING |
| B0004-T08 | Implement Directed Autonomy (Task/Blueprint Filtering) | PENDING |
| B0004-T09 | Refine Industrial Reporting (Log Filtering & Error Collapsing) | PENDING |
| B0004-T10 | Enable Subagent Feedback and Enforce Foreman Delegation Protocol | PENDING |
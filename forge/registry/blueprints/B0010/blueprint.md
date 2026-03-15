# B0010: LLM-OPTIMIZED SOURCE STANDARDS (THE SCALPEL)
Status: VERIFIED

## 1. OBJECTIVE
- INTENT: Implement and enforce SCALPEL standards defined in S0010.
- SCOPE: Refactor monolithic source files and establish automated verification tools.
- GOAL: Ensure development remains within cognitive capacity thresholds.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
- PROTOCOL: Enforce SCALPEL standards lifecycle-wide.
- PLANNING: Planner designs for modularity at start.
- IMPLEMENTATION: Strict file size and SRP enforcement.
- REVIEW: ModularityValidator integrated into review pipeline.
- HOTSPOTS: Target tools.rs, work.rs, and workspace.rs for refactoring.
- HEALTH TOOL: check_module_health tool added to Furnace.

### 2.2 Provable Properties (Invariants)
- P-1 (Context Optimization): Average file size across refactored crates below 200 lines.
- P-2 (Traceability): Every source file maps to specific architectural module or requirement.

### 2.3 External Dependencies
- None

## 3. BDD SCENARIOS (RE-31)
- Threshold Violation: GIVEN source file exceeding threshold, WHEN review executed, THEN ModularityValidator SHALL fail quality gate.
- Refactor Integrity: GIVEN refactored modular component, WHEN tests executed, THEN aggregate coverage SHALL be >95%.

## 4. SUCCESS CRITERIA
- Limit Adherence: 100% adherence to SCALPEL limits for non-generated files.
- Coverage Maintenance: Aggregate coverage maintained at 95%+.
- Gate Enforcement: Automated enforcement active in Quality Gate.

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0010-T01 | Update Forge Protocol with SCALPEL requirements | COMPLETED |
| B0010-T02 | Implement check_module_health tool in The Furnace | COMPLETED |
| B0010-T03 | Integrate Modularity Verification into Auditor spec | COMPLETED |
| B0010-T04 | Refactor tools.rs into modular sub-modules | COMPLETED |
| B0010-T05 | Refactor work.rs into modular sub-modules | COMPLETED |
| B0010-T06 | Refactor workspace.rs into modular sub-modules | COMPLETED |
| B0010-T07 | Update Planner Spec for Modular Design (RE-35) | COMPLETED |

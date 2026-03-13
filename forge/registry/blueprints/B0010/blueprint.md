# B0010: LLM-OPTIMIZED SOURCE STANDARDS (THE SCALPEL)
Status: VERIFIED

## 1. OBJECTIVE
The objective of this blueprint is to implement and enforce the SCALPEL standards defined in Specification S0010. This involves refactoring existing monolithic source files into modular sub-components and establishing automated verification tools to ensure all future development remains within "Cognitive Capacity Thresholds" for LLM agents.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
The SCALPEL standards are implemented as a facility-wide protocol. Enforcement occurs at three levels:
1.  **Planning Level:** The Planner agent is updated to design for modularity from the start.
2.  **Implementation Level:** Strict file size and Single Responsibility Principle (SRP) enforcement during the TDD pulse.
3.  **Review Level:** An automated `ModularityValidator` integrated into the `forge review` pipeline.

The following "context hotspots" are targeted for refactoring:
- **The Furnace Tools (`tools.rs`):** Split into `tools/registry.rs`, `tools/workspace.rs`, `tools/verification.rs`, `tools/agent.rs`, and `tools/system.rs`.
- **The Governor (`work.rs`):** Split into `work/orchestrator.rs`, `work/worker.rs`, `work/crisis.rs`, and `work/utils.rs`.
- **Workspace Manager (`workspace.rs`):** Split into `workspace/git.rs`, `workspace/sanitization.rs`, and `workspace/discovery.rs`.

A new `check_module_health` tool is added to The Furnace to report on file metrics (line count, symbol density). This is used by the `ModularityValidator` in `forge-core` to verify compliance during the review phase.

### 2.2 Provable Properties (Invariants)
- **P-1 (Context Optimization)**: The system shall ensure the average file size across refactored crates remains below 200 lines to optimize LLM reasoning.
- **P-2 (Traceability)**: The system shall ensure every new source file can be mapped back to a specific architectural module or requirement.

### 2.3 External Dependencies
- None

## 3. BDD SCENARIOS (RE-31)
- **GIVEN** a source file that exceeds the cognitive capacity threshold **WHEN** the `forge review` command is executed **THEN** the `ModularityValidator` shall fail the quality gate AND the Auditor shall mandate a modular decomposition pass.
- **GIVEN** a newly refactored modular sub-component **WHEN** tests are executed via `cargo test` **THEN** aggregate coverage across the workspace shall be restored to >95% AND each module shall have targeted sibling tests.

## 4. SUCCESS CRITERIA
- 100% adherence to SCALPEL limits for non-generated files.
- Aggregate coverage restored to 95%+.
- Automated enforcement active in the Quality Gate.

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

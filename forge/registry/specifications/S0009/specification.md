# S0009: LLM-OPTIMIZED SOURCE STANDARDS (THE SCALPEL)

## 1. STATEMENT OF INTENT
- INTENT: Enforce Scalpel approach to software manufacturing.
- SCOPE: Mandate architectural modularity and cognitive capacity thresholds.
- GOAL: Ensure agents can reason, modify, and verify code with 100% accuracy.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 Lifecycle-Wide Modularity (The Scalpel)
- Ubiquitous: The system shall enforce Cognitive Capacity Thresholds across manufacturing lifecycle.
- Ubiquitous: All source code and documentation shall be optimized for atomic LLM reasoning.
- Ubiquitous: The system shall enforce Machine-First Documentation Protocol for all Specifications and Blueprints.
- Ubiquitous: The Machine-First Documentation Protocol shall prohibit aesthetic markdown formatting.
- Ubiquitous: The Machine-First Documentation Protocol shall require concise declarative bullet points or Key: Value pairs.

### 2.2 Planning Standards (The Planner)
- Ubiquitous: The Planner shall decompose Blueprints into Tasks within Cognitive Capacity Thresholds.
- Ubiquitous: The Planner shall explicitly define modular architecture in Blueprint Technical Design.

### 2.3 Implementation Standards (The Smith)
- Ubiquitous: The Smith shall implement code by prioritizing Targeted Modularity and Single Responsibility.
- Ubiquitous: The Smith shall prioritize decomposition of files exceeding cognitive thresholds.

### 2.4 Verification Standards (The Auditor & Inspector)
- Ubiquitous: The Auditor shall verify adherence to SCALPEL standards.
- Ubiquitous: The Auditor and Inspector shall verify implementation adherence to modular design.
- Event-driven: When an implementation violates SCALPEL standards, the system shall fail the Quality Gate.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- Complex Algorithms: GIVEN a complex algorithm, WHEN the cognitive threshold is exceeded, THEN the system SHALL require a Pragmatic Exclusion justification.
- Generated Files: GIVEN a large file, WHEN it is scanned by the Auditor, THEN the system SHALL ignore files containing the @generated marker.

### 3.2 Provable Properties (Invariants)
- P-1 (Granularity): Every source file can be mapped back to a specific architectural module or requirement.
- P-2 (Traceability): No file shall grow beyond cognitive capacity without being flagged for decomposition.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Enforcement of the `@generated` marker exemption described in Edge Case 3.1 — `ModularityValidator::check_file_health` currently exempts only test files (by directory/filename heuristic: `tests/`, `property_tests/`, `*_test.rs`, `*_tests.rs`, `test.rs`, `tests.rs`), not files carrying an `@generated` marker.
- Non-Goal: Refactoring source files beyond the three named hotspots (`tools.rs`, `work.rs`, `workspace.rs`) — SCALPEL is enforced going forward via the Quality Gate; no blueprint-mandated retroactive sweep of the rest of the codebase.
- Non-Goal: A hard, non-configurable line limit — thresholds (`max_file_lines`, `max_test_file_lines`) are read from `manifest.json`, not compiled-in constants.

### 4.2 Technical Constraints (RE-35)
- No new external dependencies (B001: "External Dependencies: None"); `verify_modularity` reuses the existing `forge_core::validator::ModularityValidator`.
- Enforced thresholds sourced from `forge/registry/manifest.json` `config.modularity`: `max_file_lines` (500) / `max_test_file_lines` (6000), superseding Blueprint B001's originally stated "<200 lines" target (P-1) in favor of the Vision-level "<500 lines" SCALPEL standard.
- Violations raise `RE-33` ("SCALPEL modularity violation... Decomposition required") from `ModularityValidator::check_file_health`.

### 4.3 Architectural Rationale
- Selected Approach: A single reusable `ModularityValidator` (line count plus struct/enum/fn/impl density) invoked both ad hoc via the `verify_modularity` MCP tool and as part of `run_quality_gates`, with limits externalized to `manifest.json` rather than hardcoded.
- Alternatives Considered: A hardcoded, uniform 200-line ceiling for all files (B001 P-1) — discarded in favor of a higher, configurable general limit (500) plus a separate, larger test-file limit (6000), since test modules legitimately aggregate many small cases.
- Expected Consequences: The `@generated`-marker exemption from Edge Case 3.1 remains unimplemented; large generated/boilerplate files are only exempted if they happen to match the test-file heuristics.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- Standard Adherence: 100% of non-generated source files adhere to SCALPEL standards.
- Modular Refactoring: Core orchestration and tool files are refactored into modular components.
- Automated Enforcement: Auditor autonomously rejects PRs violating cognitive capacity thresholds.

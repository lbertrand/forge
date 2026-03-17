# S0012: FACILITY EVOLUTION & PRIORITIZATION
Status: VERIFIED

## 1. STATEMENT OF INTENT
- INTENT: Provide a mechanism to prioritize high-level architectural changes (Specifications/Blueprints) over existing work.
- SCOPE: Registry Manifest updates, Governor task selection logic, and Quality Gate enforcement.
- GOAL: Support agile facility evolution by allowing the Director to force-prioritize specific specifications and configure quality thresholds.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 Centralized Prioritization
- Ubiquitous: The system shall support an optional `production_schedule` field in the `forge/registry/manifest.json`.
- State-driven: While `production_schedule` is present, the Facility Governor shall prioritize tasks belonging to specifications listed in the array according to their order.
- Ubiquitous: Specification IDs listed earlier in the `production_schedule` array shall have higher priority than those listed later.

### 2.2 Default Selection Logic
- Optional: When `production_schedule` is missing or empty, the system shall default to alphabetical/dependency-based task selection.
- Ubiquitous: Tasks not belonging to any specification in the `production_schedule` list shall be executed after all prioritized tasks are exhausted.

### 2.3 Status Visibility & Interactive Management
- Ubiquitous: The `forge status` command shall provide a high-signal dashboard view that prioritizes the `production_schedule`, condenses the backlog, and summarizes completed work.
- Event-driven: When the `forge priority` command is issued, the system shall provide an interactive interface to reorder the `production_schedule` list.
- Ubiquitous: The `forge priority` interface shall only display specifications with statuses: APPROVED or IMPLEMENTATION.
- Ubiquitous: DRAFT, PROPOSED, VERIFIED, and COMPLETED specifications shall be excluded from the priority ordering interface.

### 2.4 Quality Gate Thresholds
- Ubiquitous: The system shall support manifest-driven thresholds for quality gates (e.g., minimum coverage percentage, maximum file line count).
- Ubiquitous: The `forge review` command shall enforce these thresholds and report failures if they are not met, even if the underlying tools (e.g., Tarpaulin) succeed.
- Ubiquitous: The `forge review` command shall provide a high-signal dashboard output summarizing all compliance checks and mandated quality gates.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- Missing Spec ID: GIVEN a manifest with an invalid Specification ID in `production_schedule`, WHEN the Governor performs a sweep, THEN the system SHALL ignore the invalid ID and continue with valid ones.
- Priority Conflict: GIVEN a task depends on a lower-priority task, WHEN the Governor evaluates execution order, THEN the task's functional dependencies SHALL take precedence over high-level execution priority (ensuring correctness).
- Below Threshold: GIVEN a project with 90% coverage and a 95% threshold, WHEN `forge review` is run, THEN the coverage gate SHALL fail.

### 3.2 Provable Properties (Invariants)
- P-1 (Precedence): For any two independent READY tasks T1 (from S1) and T2 (from S2), if S1 precedes S2 in `production_schedule`, T1 must be selected before T2.
- P-2 (Functional Integrity): High-level priority cannot override functional task-level dependencies (`depends_on`).
- P-3 (Threshold Enforcement): A quality gate result MUST be rejected if it does not meet the manifest-defined threshold.

## 4. SUCCESS CRITERIA
- Targeted Execution: Setting `production_schedule: ["S0011"]` results in only `S0011` tasks being picked up by `forge work`.
- Transparent Ordering: `forge status` correctly renders specifications in the prioritized order.
- Threshold Rigor: The facility correctly rejects work that falls below the 95% coverage or 500-line modularity threshold.
- Zero Regressions: Projects without priority lists or custom thresholds continue to function using default mandated values.

# S0011: FACILITY EVOLUTION & PRIORITIZATION

## 1. STATEMENT OF INTENT
- INTENT: Provide a mechanism to prioritize high-level architectural changes (Specifications/Blueprints) over existing work.
- SCOPE: Registry Manifest updates, Governor task selection logic, and Quality Gate enforcement.
- GOAL: Support agile facility evolution by allowing the Director to force-prioritize specific specifications and configure quality thresholds.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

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
- Ubiquitous: The `forge review` command shall enforce these thresholds and report failures if they are not met, even if the underlying tools (e.g., llvm-cov) succeed.
- Ubiquitous: The `forge review` command shall provide a high-signal dashboard output summarizing all compliance checks and mandated quality gates.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Missing Spec ID: GIVEN a manifest with an invalid Specification ID in `production_schedule`, WHEN the Governor performs a sweep, THEN the system SHALL ignore the invalid ID and continue with valid ones.
- Priority Conflict: GIVEN a task depends on a lower-priority task, WHEN the Governor evaluates execution order, THEN the task's functional dependencies SHALL take precedence over high-level execution priority (ensuring correctness).
- Below Threshold: GIVEN a project with 90% coverage and a 95% threshold, WHEN `forge review` is run, THEN the coverage gate SHALL fail.

### 3.2 Provable Properties (Invariants)
- P-1 (Precedence): For any two independent READY tasks T1 (from S1) and T2 (from S2), if S1 precedes S2 in `production_schedule`, T1 must be selected before T2.
- P-2 (Functional Integrity): High-level priority cannot override functional task-level dependencies (`depends_on`).
- P-3 (Threshold Enforcement): A quality gate result MUST be rejected if it does not meet the manifest-defined threshold.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Reordering or preempting tasks that are already in progress — prioritization only sorts READY tasks at selection time; running work is never interrupted (B001 §2.1, T02).
- Non-Goal: Including specifications in DRAFT, PROPOSED, VERIFIED, or COMPLETED status in the `production_schedule` — both the `forge priority` interface (T04) and the Sync Tool's automatic pruning (T06) exclude or remove these statuses.
- Non-Goal: Storing derived status (IMPLEMENTATION, VERIFIED) in Markdown or Manifest files — status is held exclusively in the Registry/Blueprint manifests under the "Single Truth" model (T13).
- Non-Goal: Modifying Markdown "Status:" lines via the sync tool (T13).
- Non-Goal: Verifying environment/dependency requirements for quality gates marked NOT MANDATED during initialization (T09).

### 4.2 Technical Constraints (RE-35)
- `Manifest` struct (`crates/forge-core/src/registry/manifest.rs`): extended in place with `pub production_schedule: Option<Vec<String>>` (B001 §2.1).
- Orchestrator (`crates/forge-cli/src/commands/work/orchestrator.rs`): existing module, modified to sort READY tasks by `production_schedule` (B001 §2.1, T02).
- Status view (`crates/forge-cli/src/commands/status.rs`): existing module, modified for priority-ordered, dashboard-style display (B001 §2.1, T03, T07).
- New CLI module `crates/forge-cli/src/commands/priority.rs`: interactive reordering interface (B001 §2.1, T04).
- `llvm-cov`: existing coverage tool consulted by `forge review`; the manifest-defined threshold gate is enforced independently of the tool's own pass/fail result (spec §2.4, T11, T12).
- External Dependencies: None — no new external crate is introduced for prioritization, dashboarding, or quality-gate enforcement (B001 §2.3).

### 4.3 Architectural Rationale
- Selected Approach: An ordered `production_schedule: Option<Vec<String>>` list in `manifest.json`, consulted by the Governor at task-selection time to sort READY tasks, with per-task `depends_on` dependencies always taking precedence over spec-level priority (P-1/P-2), and schedule membership auto-pruned by the Sync Tool to specifications in APPROVED or IMPLEMENTATION status (T06).
- Alternatives Considered: Alphabetical/dependency-based selection (pre-existing default) — not discarded; retained as the fallback behavior when `production_schedule` is absent or empty (spec §2.2; B001 P-2 Stability). No other alternative architectures are documented in the blueprint or task files.
- Expected Consequences: Projects without a `production_schedule` continue to function unchanged (Zero Regressions, B001 §2.2/§4). Spec-level priority can never violate task-level correctness: `depends_on` ordering always wins over `production_schedule` ordering (P-1/P-2). Directors do not need to manually curate schedule validity — ineligible specifications (DRAFT, PROPOSED, VERIFIED, COMPLETED) are continuously pruned by the Sync Tool (T06). Quality gate thresholds (95% coverage, 500-line modularity limit) become manifest-configurable and are enforced as a distinct rejection condition even when underlying tools (e.g., `llvm-cov`) report success (T12). Authoritative status representation consolidates onto Registry/Blueprint manifests; Markdown files no longer carry or receive status-line updates (T13) — a scope expansion beyond pure prioritization surfaced during implementation.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- Targeted Execution: Setting `production_schedule: ["S0011"]` results in only `S0011` tasks being picked up by `forge work`.
- Transparent Ordering: `forge status` correctly renders specifications in the prioritized order.
- Threshold Rigor: The facility correctly rejects work that falls below the 95% coverage or 500-line modularity threshold.
- Zero Regressions: Projects without priority lists or custom thresholds continue to function using default mandated values.

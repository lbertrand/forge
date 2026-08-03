# S0007: APPEND-ONLY SPECIFICATION & RUNTIME HYGIENE PROTOCOL

## 1. STATEMENT OF INTENT
- INTENT: Mandate an Append-Only ledger for all Specifications to preserve historical traceability.
- SCOPE: Deprecate mutable Proposals and define strict separation between transient runtime state and permanent archival records.
- GOAL: Maintain repository hygiene and structural integrity.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 The Append-Only Ledger
- Ubiquitous: The system shall treat all Sxxxx.md specifications as immutable once their associated Blueprint reaches VERIFIED status.
- Event-driven: When an architectural change is required, the Analyst shall author a new sequentially numbered Specification.
- Ubiquitous: Every new Specification shall explicitly declare which previous sections or rules it supersedes.

### 2.2 The Runtime Namespace
- Ubiquitous: The system shall consolidate all transient ephemeral state into a dedicated _runtime/ namespace within the forge/ directory.
- Ubiquitous: The system shall ensure the _runtime/ directory is explicitly ignored by version control.

### 2.3 The Archival Sweep
- Event-driven: When the Governor transitions a task to COMPLETED, the system shall autonomously perform an Archival Sweep.
- Ubiquitous: During the Archival Sweep, the system shall move audit.log entries, Crisis Dashboards, and reflections to forge/archives/.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- Legacy Proposals: GIVEN the system boots with S0007 active, WHEN legacy Pxxxx proposals exist, THEN the system SHALL treat them as legacy artifacts.
- Concurrent Sweep: GIVEN multiple tasks are completing and merging, WHEN the Archival Sweep is triggered, THEN the sweep SHALL be atomic and thread-safe.

### 3.2 Provable Properties (Invariants)
- P-1 (Runtime Ephemerality): No file within the forge/_runtime/ namespace shall be tracked or committed.
- P-2 (Specification Immutability): Once a Specification's associated Blueprint is VERIFIED, the Specification source file shall remain immutable.
- P-3 (Traceability Ledger): Every architectural evolution must be represented by a unique sequentially numbered Specification file.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Automatic migration or conversion of legacy `Pxxxx` proposal files into the new Specification ledger — legacy proposals are treated as historical artifacts only, not backfilled (Edge Case 3.1 "Legacy Proposals").
- Non-Goal: Redesigning the `work.rs` Baton-Passing loop or the furnace call-limit safety valve — T04 only restores line coverage after those changes land; the loop's own design is out of scope of S0007.
- Non-Goal: Mechanical enforcement of Specification immutability (P-2) via a git hook or validator — no such check exists in `crates/forge-core/src/validator/`; immutability is a documented Analyst/Planner protocol convention (T01), not tooling-blocked.

### 4.2 Technical Constraints (RE-35)
- No new external dependencies (B001: "External Dependencies: None").
- `.gitignore`: `forge/_runtime/` is the sole mechanism excluding ephemeral state from version control (P-1); `forge/archives/` is intentionally tracked as the permanent record.
- Existing Git tooling (already-approved `git2`/shell `git`, per S0003) is reused by the Governor merge command to physically relocate archived artifacts — no new archival storage layer introduced.

### 4.3 Architectural Rationale
- Selected Approach: Filesystem convention (`_runtime/` for ephemeral state, `archives/` for permanent record) enforced via `.gitignore` and an inline Archival Sweep step in the existing merge command, rather than a new persistence layer or background service.
- Alternatives Considered: A dedicated archival daemon/service — discarded; the Governor merge pulse is the only point where task completion is finalized, making an inline sweep sufficient and avoiding an extra long-running process.
- Expected Consequences: Specification immutability (P-2) and legacy-proposal handling (Edge Case 3.1) rely on process discipline rather than automated blocking — a manual edit to a VERIFIED `Sxxxx.md` file is not currently prevented by tooling.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- Proposal Removal: Permanent removal of forge/proposals/ directory and Proposal struct.
- Runtime Consolidation: Successful consolidation of all transient state into _runtime/ namespace.
- Archival Completion: Successful execution of Archival Sweep by forge merge command.
- Ledger Integrity: No modifications to existing Sxxxx.md files after blueprint verification.

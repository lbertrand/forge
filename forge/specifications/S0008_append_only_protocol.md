# S0008: APPEND-ONLY SPECIFICATION & RUNTIME HYGIENE PROTOCOL
Status: VERIFIED

## 1. STATEMENT OF INTENT
This specification mandates an "Append-Only" ledger for all Specifications (`Sxxxx.md`) to preserve perfect historical traceability of the facility's design decisions. It deprecates the use of mutable "Proposals" and defines a strict separation between transient runtime state and permanent archival records to maintain repository hygiene and structural integrity.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 The Append-Only Ledger
- Ubiquitous: The system shall treat all `Sxxxx.md` specifications as immutable once their associated Blueprint reaches the `VERIFIED` status.
- Event-driven: When an architectural change is required to an implemented system, the Analyst shall author a new, sequentially numbered Specification rather than modifying the original document.
- Ubiquitous: Every new Specification shall explicitly declare which previous sections or rules it supersedes (e.g., "This supersedes S0001 section 2.1").

### 2.2 The Runtime Namespace
- Ubiquitous: The system shall consolidate all transient, ephemeral state (active Git worktrees, active MCP tool logs, unresolved Crisis Dashboards, and process locks) into a dedicated `.runtime/` namespace within the `forge/` directory.
- Ubiquitous: The system shall ensure the `.runtime/` directory is explicitly ignored by version control to prevent repository bloat.

### 2.3 The Archival Sweep
- Event-driven: When the Governor transitions a task to `COMPLETED` via the `forge merge` command, the system shall autonomously perform an Archival Sweep for that task's Blueprint.
- Ubiquitous: During the Archival Sweep, the system shall move the task's `audit.log` entries, associated Crisis Dashboards, and Post-Pulse Reflections to the `forge/archives/{BlueprintID}/` directory structure.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- **Legacy Proposals:** GIVEN the system boots with S0008 active AND legacy `Pxxxx` proposals exist in the registry THEN the system must treat them as legacy artifacts and enforce Append-Only rules for all future changes.
- **Concurrent Sweep:** GIVEN multiple tasks are completing and merging simultaneously THEN the Archival Sweep must be atomic and thread-safe to prevent file collisions or data loss in the `forge/archives/` directory.

### 3.2 Provable Properties (Invariants)
- **P-1 (Runtime Ephemerality):** No file within the `forge/.runtime/` namespace shall ever be tracked or committed to the primary Git repository.
- **P-2 (Specification Immutability):** Once a Specification's associated Blueprint is marked `VERIFIED`, the Specification's source file (`Sxxxx.md`) shall remain immutable.
- **P-3 (Traceability Ledger):** Every architectural evolution must be represented by a unique, sequentially numbered Specification file, ensuring a non-repudiable audit trail of intent.

## 4. SUCCESS CRITERIA
- Permanent removal of the `forge/proposals/` directory and the `Proposal` struct from the `forge-core` crate.
- Successful consolidation of all transient state into the `.runtime/` namespace.
- The `forge merge` command successfully executes the Archival Sweep, populating `forge/archives/` for completed tasks.
- No modifications to existing `Sxxxx.md` files are detected after their corresponding blueprints have been verified.

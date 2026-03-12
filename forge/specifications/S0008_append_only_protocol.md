# S0008: APPEND-ONLY SPECIFICATION & RUNTIME HYGIENE PROTOCOL
Status: IMPLEMENTATION

## 1. STATEMENT OF INTENT
This specification deprecates the use of mutable "Proposals" for architectural changes. It mandates an "Append-Only" ledger for Specifications (`Sxxxx.md`) to preserve perfect historical traceability of the facility's design decisions. Additionally, it defines a strict separation between transient runtime state and permanent archival records to maintain repository hygiene.

This specification supersedes the Proposal lifecycle defined in `P0001` and modifies the artifact archival rules in `S0003`.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 The Append-Only Ledger
- Ubiquitous: The system shall treat all `Sxxxx.md` specifications as Immutable once their associated Blueprint reaches the `VERIFIED` status.
- Event-driven: When an architectural change is required to an implemented system, the Analyst shall author a new, sequentially numbered Specification (e.g., `S0008`) rather than modifying the original document.
- Ubiquitous: The system shall ensure every new Specification explicitly declares which previous sections or rules it supersedes (e.g., "This supersedes S0001 section 2.1").

### 2.2 The Runtime Namespace
- Ubiquitous: The system shall consolidate all transient, ephemeral state into a dedicated `.runtime/` namespace within the `forge/` directory.
- Ubiquitous: The system shall ensure `.runtime/workspaces/` contains all active Git worktrees.
- Ubiquitous: The system shall ensure `.runtime/audit/` contains all active MCP tool logs.
- Ubiquitous: The system shall ensure `.runtime/crisis/` contains all active, unresolved Crisis Dashboards.
- Ubiquitous: The system shall ensure `.runtime/furnace.lock` is used for process synchronization.
- Ubiquitous: The system shall ensure the `.runtime/` directory is explicitly ignored by version control.

### 2.3 The Archival Sweep
- Event-driven: When the Governor executes the `forge merge` command and successfully transitions a task to `COMPLETED`, the system shall autonomously perform an Archival Sweep for that task's Blueprint.
- Ubiquitous: During the Archival Sweep, the system shall move the task's `audit.log` entries to `forge/archives/{BlueprintID}/audit/`.
- Ubiquitous: During the Archival Sweep, the system shall move any associated Crisis Dashboards to `forge/archives/{BlueprintID}/crisis/`.
- Ubiquitous: During the Archival Sweep, the system shall move the task's Post-Pulse Reflection to `forge/archives/{BlueprintID}/reflections/`.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- **Proposal Residue:** 
    - **GIVEN** existing `Pxxxx` proposals in the registry,
    - **WHEN** the system boots with S0008 active,
    - **THEN** the system SHALL treat them as legacy artifacts and enforce the new Append-Only rules for all future changes.

### 3.2 Provable Properties (Invariants)
- **Runtime Ephemerality:** No file within `forge/.runtime/` shall ever be tracked by the primary Git repository.
- **Specification Immutability:** No `Sxxxx.md` file with a completed blueprint shall be modified in subsequent commits.

## 4. SUCCESS CRITERIA
- The `forge/proposals/` directory is permanently removed.
- The `Proposal` struct is removed from `forge-core`.
- The `forge merge` command successfully executes the Archival Sweep.

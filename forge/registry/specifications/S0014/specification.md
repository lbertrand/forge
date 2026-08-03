# S0014: JSON SCHEMA GOVERNANCE & PARTIAL PATCHING

## 1. STATEMENT OF INTENT
- INTENT: Formalize Registry structure via JSON Schema and optimize state management through atomic partial updates.
- SCOPE: Registry JSON artifacts (Manifest, Tasks), Runtime state (Pulse States, Crisis Reports), and validation gates. Audit logs remain immutable records.
- GOAL: Leverage JSON readability, ensure integrity via formal validation, and optimize agent throughput with atomic updates.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 JSON Governance
- Ubiquitous: The system SHALL use standard `serde_json` for all serialization/deserialization.
- Ubiquitous: The system SHALL treat `.json` files as the exclusive Primary Source of Truth for state.

### 2.2 Schema Enforcement
- Event-driven: WHEN a `write_*` or `patch_*` operation is attempted, the system SHALL validate the speculative result against the canonical JSON Schema definition before committing to disk.
- Ubiquitous: Canonical JSON Schema definitions for all stateful entities (Manifest, Task, Pulse, Crisis) SHALL be maintained in 'forge/assets/schemas/'.
- Ubiquitous: The facility binary SHALL embed these canonical schemas and ensure they are distributed to the project's 'forge/assets/schemas/' directory during 'init' and 'update' operations to ensure agent visibility.

### 2.3 Partial State Updates (Patching)
- Ubiquitous: The system SHALL support atomic partial updates (Patches) to all stateful JSON files.
- Event-driven: WHEN a patch operation is requested, the system SHALL apply it atomically to the in-memory state.
- Ubiquitous: All facility commands (e.g., `forge sync`, `forge work`) SHALL utilize granular patching for status updates and incremental changes, avoiding full-file rewrites.
- Ubiquitous: Agents SHALL be provided with MCP tools (e.g., `patch_task`, `patch_manifest`, `patch_pulse`, `patch_crisis`) that perform granular state modifications.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Schema Violation: GIVEN an invalid Manifest JSON (e.g., missing required fields), WHEN a write operation is attempted, THEN the system SHALL reject the operation and return a schema validation error.
- Invalid Patch Path: GIVEN a patch operation targeting a non-existent field, WHEN the patch is applied, THEN the system SHALL fail the transaction and preserve the original state.
- Patch Type Mismatch: GIVEN a patch attempt (e.g., string to integer), WHEN the change is applied to the in-memory state, THEN the system SHALL validate the speculative result against the canonical schema and REJECT the transaction if validation fails.
- Concurrent Patching: GIVEN two rapid patch operations on the same file, WHEN they are executed, THEN the underlying transaction layer SHALL ensure they are applied sequentially and maintain atomicity.

### 3.2 Provable Properties (Invariants)
- P-1 (Strict Schema): All Registry and Runtime files MUST validate against their respective canonical JSON Schemas.
- P-2 (Atomicity): All partial updates must be atomic. If validation of the speculative result fails, the target state remains original and consistent.
- P-3 (Efficiency): State propagation shall prioritize `patch` operations over full-artifact rewrites.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Real-time collaborative multi-user editing (The facility operates via sequential agent pulses).
- Non-Goal: Automatic JSON Schema generation from Rust structs (Schemas in `forge/assets/schemas/` are the authoritative source).
- Non-Goal: Patching of binary assets or non-JSON artifacts (e.g., Markdown blueprints, audit logs).

### 4.2 Technical Constraints (Technical Core)
- **Serialization:** `serde_json` (Standard Rust serialization).
- **Validation:** `jsonschema` (Rust implementation for schema validation).
- **Patching Strategy:** RFC 6902 (JSON Patch) for granular and standardized state updates.
- **Concurrency:** `fs2` (File-level advisory locks for cross-process atomicity).

### 4.3 Alternative Exploration (Divergent Thinking)
- **Path A: JSON Patch (RFC 6902):** Explored using a standardized array of operations (add, replace, remove). 
    - *Selected:* Mandated as the standard for all granular updates to ensure compliance and prevent "array-replacement" data loss.
- **Path B: Custom Field-Level Patching (Deprecated):** Direct field-level updates via dot-notation.
    - *Rationale:* While simpler, it lacks the ability to perform precise array manipulations (e.g., appends) required by the Forge protocol. Still supported for legacy compatibility but RFC 6902 is preferred.

### 4.4 Identifier Format Deviations (RE-49/RE-50)
- Grandfathered: Blueprint `B014` (matching the parent Specification number rather than restarting at `B001`) predates strict RE-49/RE-50 enforcement. Retroactive renumbering is intentionally out of scope: 150+ commits and 8 archived task logs already reference `S0014-B014`; renaming would sever historical traceability rather than restore it. New blueprints MUST restart numbering at `B001`.

## 5. SUCCESS CRITERIA
- JSON Governance: 100% of Registry and Runtime state files adhere to their respective JSON Schemas.
- Validation Rigor: The facility rejects any state modification that violates the canonical schema.
- Patch-First Performance: All facility commands (e.g., `forge status`, `forge work`) utilize `patch_*` tools for field-level updates, reducing disk I/O and context noise.
- Zero Regressions: Existing project workflows continue to operate correctly after switching to JSON-exclusive state management.

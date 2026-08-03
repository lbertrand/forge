# B014: JSON SCHEMA & PATCHING ARCHITECTURE (REVISED)

> Note: This blueprint documents a mid-flight architectural revision and intentionally extends beyond the canonical 4-section blueprint template — Section 4 (Task Sequence) and Section 6 (Industrial Quality) are additive, tracking what changed under the revision and a specific exhaustive-testing mandate respectively. Numbering is sequential and complete; this is a deliberate structural deviation, not a defect.

## 1. OBJECTIVE
- INTENT: Implement JSON Schema governance and atomic partial update mechanisms for the Forge Registry and Runtime state.
- GOAL: Establish strict schema enforcement and optimize state propagation via field-level patching while maintaining 95% aggregate coverage across the facility.

## 2. TECHNICAL DESIGN

### 2.1 Architecture Overview
- **SCHEMA REGISTRY:** Centralized storage of JSON Schemas in `forge/assets/schemas/` for `manifest`, `task`, `pulse`, and `crisis` entities. These schemas SHALL be embedded in the facility binary and distributed during `init` and `update`.
- **VALIDATION MIDDLEWARE:** A `SchemaValidator` in `forge-core` using the `jsonschema` crate to intercept all `write` and `patch` operations.
- **FIELD-LEVEL PATCHING:** Specialized implementation for atomic field updates (e.g., `patch_task(status="READY")`) that avoids full-file rewrites and minimizes token context for agents.
- **SPECULATIVE VALIDATION:** The middleware SHALL apply patches to the in-memory state and validate the **speculative result** against the schema before committing to disk.

### 2.2 Interface Contracts (RE-29)
- `SchemaValidator::validate(entity_type, value) -> Result<()>`: pure validation, no I/O.
- `AtomicTransaction::execute_patch(patch: Value) -> Result<()>`: accepts object (dot-notation) or array (RFC 6902).

### 2.3 I/O Boundary & Trait Abstractions (RE-51, RE-52)
- Filesystem read/write for JSON files: handled by `AtomicTransaction` (already uses file locking). No additional trait needed — `AtomicTransaction` is the boundary.
- All validation logic is pure (no I/O boundary).

### 2.4 Provable Properties (Invariants)
- P-1 (State Integrity): The physical Registry files SHALL ALWAYS validate against their canonical schemas.
- P-2 (Atomic Patching): Patch operations SHALL be all-or-nothing; if validation fails, the disk state remains unchanged.
- P-3 (Concurrency Safety): File-level advisory locks SHALL be acquired during the speculative validation phase to prevent race conditions.

### 2.5 Hyrum's Law Awareness
- `field_not_found` error string is observable in tests — do not change without updating test assertions.
- Dot-notation path separator (`.`) is observable — callers depend on this format.

### 2.6 External Dependencies (RE-35)
- `jsonschema`: existing approved dependency.
- `json-patch`: new dependency for RFC 6902 — inclusion in this Blueprint satisfies RE-32.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- **Schema Violation:** GIVEN an invalid JSON payload, WHEN a write attempt occurs, THEN the validation gate SHALL reject the operation and return a descriptive schema error.
- **Invalid Patch Target:** GIVEN a patch request for a non-existent field, WHEN processed, THEN the system SHALL return a `field_not_found` error and preserve the original state.
- **Type Mismatch:** GIVEN a patch attempt that changes a field type (e.g., string to int), WHEN speculative validation runs, THEN the post-patch state SHALL fail schema check and the transaction SHALL abort.
- **Array Append:** GIVEN a JSON Patch 'add' operation with a path ending in '/-' (e.g., '/tasks/-'), WHEN processed, THEN the system SHALL append the value to the array instead of replacing it, following RFC 6902.
- **Agent Tool Usage:** GIVEN a requirement to update a task status or specific field, WHEN an agent executes the update, THEN the agent SHALL use the 'patch_*' tools with RFC 6902 operations instead of rewriting the entire JSON to minimize context and ensure atomicity.

## 4. TASK SEQUENCE (REVISED)
- **T01:** (COMPLETED) Define Canonical JSON Schemas for Registry and Runtime State.
- **T02:** (COMPLETED) Implement Validation Middleware for Full Writes in forge-core.
- **T03:** (COMPLETED) Implement Atomic Partial Updates (execute_patch) logic in forge-core.
- **T04:** (COMPLETED) Embed and Distribute JSON Schemas via Facility Evolution.
- **T05:** (COMPLETED) Implement 'patch_*' MCP tools in the Furnace Toolserver.
- **T06:** (COMPLETED) Update Agent Instructions for Patching Tools.
- **T07:** Migrate Crisis and Pulse Reports to JSON-Exclusive Schema-Governed Format.
- **T08:** Industrial Hardening: Type-Safe Enums & Schema Sync.
- **T09:** Implement RFC 6902 (JSON Patch) Support in patch_* MCP Tools.
- **T10:** Update Agent Instructions for RFC 6902 (JSON Patch) Standards.

## 5. SUCCESS CRITERIA
- RE-14 Compliance: 100% of stateful Registry/Runtime files adhere to defined JSON Schemas.
- Operational Efficiency: At least 80% of status/metadata updates utilize patching instead of full rewrites.
- Performance: Speculative validation adds < 20ms to the transaction lifecycle.
- Industrial Quality: Aggregate line coverage >= 90.0% for the Effectful Shell and 100% for Pure Core.

## 6. INDUSTRIAL QUALITY (EXHAUSTIVE PATCHING MANDATE)
- **Exhaustive Type Coverage:** GIVEN the diverse data structures in the Forge (Manifest, Task, Pulse, Crisis), WHEN implementing and verifying RFC 6902 support, THEN the Smith SHALL ensure exhaustive verification across ALL these types.
- **Data Shape Verification:** Verification MUST include:
    - **Scalars:** Replacing strings (status), booleans, and integers.
    - **Nested Objects:** Updating fields deep within objects (e.g., `config.modularity.max_file_lines`).
    - **Arrays (Standard):** Replacing entire arrays.
    - **Arrays (RFC 6902 Append):** Using the `/-` path to append elements without data loss (e.g., `depends_on`, `findings`, `memory`).
    - **Complex Transactions:** Executing multiple operations in a single patch payload (e.g., `test`, `add`, and `replace`).
    - **Transactional Integrity:** Verifying that the entire patch fails if any single operation (like `test`) fails or if the final state violates the schema.

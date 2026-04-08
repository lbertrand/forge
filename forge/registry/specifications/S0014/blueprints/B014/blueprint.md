# B014: JSON SCHEMA & PATCHING ARCHITECTURE

## 1. OBJECTIVE
- INTENT: Implement JSON Schema governance and atomic partial update mechanisms for the Forge Registry and Runtime state.
- GOAL: Establish strict schema enforcement and optimize state propagation via field-level patching.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
- **SCHEMA REGISTRY:** Centralized storage of JSON Schemas in `forge/assets/schemas/` for `manifest`, `task`, `pulse`, and `crisis` entities. These schemas SHALL be embedded in the facility binary and distributed during `init` and `update`.
- **VALIDATION MIDDLEWARE:** A `SchemaValidator` in `forge-core` using the `jsonschema` crate to intercept all `write` and `patch` operations.
- **FIELD-LEVEL PATCHING:** Specialized implementation for atomic field updates (e.g., `patch_task(status="READY")`) that avoids full-file rewrites and minimizes token context for agents.
- **SPECULATIVE VALIDATION:** The middleware SHALL apply patches to the in-memory state and validate the **speculative result** against the schema before committing to disk.

### 2.2 Provable Properties (Invariants)
- P-1 (State Integrity): The physical Registry files SHALL ALWAYS validate against their canonical schemas.
- P-2 (Atomic Patching): Patch operations SHALL be all-or-nothing; if validation fails, the disk state remains unchanged.
- P-3 (Concurrency Safety): File-level advisory locks SHALL be acquired during the speculative validation phase to prevent race conditions.

## 3. BDD SCENARIOS (RE-31)

### 3.1 Edge Case Catalog
- **Schema Violation:** GIVEN an invalid JSON payload, WHEN a write attempt occurs, THEN the validation gate SHALL reject the operation and return a descriptive schema error.
- **Invalid Patch Target:** GIVEN a patch request for a non-existent field, WHEN processed, THEN the system SHALL return a `field_not_found` error and preserve the original state.
- **Type Mismatch:** GIVEN a patch attempt that changes a field type (e.g., string to int), WHEN speculative validation runs, THEN the post-patch state SHALL fail schema check and the transaction SHALL abort.
- **Agent Tool Usage:** GIVEN a requirement to update a task status or specific field, WHEN an agent executes the update, THEN the agent SHALL use the 'patch_*' tools instead of rewriting the entire JSON to minimize context and ensure atomicity.

## 4. DECOMPOSITION (RE-27)
- **T01:** Define Canonical JSON Schemas for Registry and Runtime State (COMPLETED).
- **T02:** Implement Validation Middleware and State Migration (Full/Patch write enforcement and Crisis JSON migration).
- **T03:** Implement Atomic Partial Updates (Patching) via MCP tools (Custom Field-Level).
- **T05:** Industrial Hardening: 95% Global Coverage Restoration and Static Analysis.
- **T04:** Embed and Distribute JSON Schemas via Facility Evolution.

## 5. SUCCESS CRITERIA
- RE-14 Compliance: 100% of stateful Registry/Runtime files adhere to defined JSON Schemas.
- Operational Efficiency: At least 80% of status/metadata updates utilize patching instead of full rewrites.
- Performance: Speculative validation adds < 20ms to the transaction lifecycle.

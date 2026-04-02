# B0011: TOON TRANSITION

## 1. OBJECTIVE
- INTENT: Execute the transition of the Forge Registry from JSON to TOON as defined in S0011.
- SCOPE: Integration of `toon-format`, one-off conversion of Registry JSON files, and updating core commands to exclusively use TOON.
- GOAL: Optimize the Registry for LLM efficiency while maintaining human readability.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
- TOON INTEGRATION: Add `toon-format` and `serde` to the workspace.
- REGISTRY ABSTRACTION: Update `crates/forge-core/src/registry/` to support TOON serialization and deserialization.
- TRANSITION UTILITY: Create a temporary, standalone Rust utility (not part of the core binary) to perform the one-off conversion of `.json` to `.toon` and delete the originals.
- CORE UPDATES: Refactor `forge-cli` commands (status, work, sync, init) to operate natively with TOON.

### 2.2 Provable Properties (Invariants)
- P-1 (Lossless Conversion): The transition utility must verify that `json_to_obj(original) == toon_to_obj(converted)` for every file.
- P-2 (Format Exclusivity): No core command shall contain logic to fallback to or load from JSON files after the transition.

### 2.3 External Dependencies
- toon-format: Core TOON serialization/deserialization.
- serde: Universal data model for Rust structures.

## 3. BDD SCENARIOS (RE-31)
- Transition Success: GIVEN a project with a JSON Registry, WHEN the transition utility is run, THEN all `.json` files are replaced with valid `.toon` files and the project remains functional.
- Deserialization Integrity: GIVEN a complex TOON task file, WHEN it is loaded by the Foreman, THEN all fields (ears_requirements, status, dependencies) are correctly populated.

## 4. SUCCESS CRITERIA
- 100% Migration: Every JSON file in `forge/registry/` has been successfully converted to TOON and deleted.
- Functionality Parity: All `forge` commands (status, work, sync) operate identically with TOON as they did with JSON.
- Clean Codebase: No JSON-related parsing or migration logic remains in the core crates.

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0011-T01 | Add toon-format dependency to the workspace | COMPLETED |
| B0011-T02 | Update Registry data structures in forge-core for TOON compatibility (DECOMPOSED) | DEPRECATED |
| B0011-T03 | Implement the temporary transition utility for one-off conversion | PENDING |
| B0011-T04 | Execute the Registry migration (one-off conversion and deletion) | PENDING |
| B0011-T05 | Refactor core tools to exclusively use TOON for Registry I/O | PENDING |
| B0011-T06 | Verify global facility stability and token savings | PENDING |
| B0011-T07 | Implement TOON-Logic Schema Registry and Furnace (MCP) integration | PENDING |
| B0011-T08 | Implement Dual-Format (JSON/TOON) Support in forge-core Registry I/O | COMPLETED |
| B0011-T09 | Refactor the-furnace (MCP) Registry Tools for Dual-Format Compatibility | COMPLETED |
| B0011-T10 | Refactor forge-cli commands for Dual-Format Compatibility (JSON/TOON) | COMPLETED |
| B0011-T11 | Verify Dual-Format Facility Integration and Operation | IN_PROGRESS |
| B0011-T12 | Phase-out JSON support and purge dependencies from forge-core | PENDING |

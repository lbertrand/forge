# B014: JSON SCHEMA & PATCHING ARCHITECTURE

## 1. OBJECTIVE
- INTENT: Implement JSON Schema governance and atomic partial update mechanisms for the Forge Registry.

## 2. TECHNICAL DESIGN
- SCHEMA DEFINITION: Create `forge/assets/schemas/` containing JSON Schema definitions.
- VALIDATION GATE: Implement `validator/schema.rs` in `forge-core` using `jsonschema` crate.
- PATCHING PRIMITIVES: Implement `RegistryPatch` trait and expose `patch_*` tools in Furnace.
- CORE CLEANUP: Remove `toon-format` and purge all legacy dual-parsing logic.

## 3. SUCCESS CRITERIA
- JSON Governance: 100% adherence to JSON Schema.
- Atomic Patching: Core registry commands perform partial updates atomically.
- Codebase Cleanliness: Zero TOON/migration legacy logic.

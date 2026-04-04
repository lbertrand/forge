# B014: JSON SCHEMA & PATCHING ARCHITECTURE

## 1. OBJECTIVE
- INTENT: Implement JSON Schema governance and atomic partial update mechanisms for the Forge Registry and Runtime state.

## 2. TECHNICAL DESIGN
- SCHEMA DEFINITION: Create `forge/assets/schemas/` containing JSON Schema definitions for `manifest`, `task`, and `pulse` entities.
- VALIDATION GATE: Implement `validator/schema.rs` in `forge-core` using `jsonschema` crate to intercept all I/O.
- PATCHING PRIMITIVES: Implement `RegistryPatch` trait (based on JSON Patch RFC 6902 subset) in `forge-core` and expose `patch_*` tools in Furnace for Tasks, Manifests, and Pulses.
- PATCH-FIRST ORCHESTRATION: Refactor all facility commands to utilize `patch` primitives for field-level updates.
- CORE CLEANUP: Remove `toon-format` and purge all legacy dual-parsing logic.

## 3. SUCCESS CRITERIA
- JSON Governance: 100% adherence to JSON Schema for all stateful files.
- Atomic Patching: All facility commands perform partial updates atomically and are the default path.
- Codebase Cleanliness: Zero TOON/migration legacy logic.

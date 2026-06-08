# B001: Migration Engine & Version Alignment

## 1. OBJECTIVE
- INTENT: Implement the core migration logic and version handshake to protect the facility from bootstrap deadlocks.
- GOAL: Decouple the persisted state version from the binary version via dynamic up-conversion.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
The system introduces a `MigrationEngine` in `forge-core::registry`. It intercepts raw JSON artifacts during I/O, transforms them via a chain of `SchemaMigration` implementations, and passes the updated JSON to the standard `serde` deserializer.

### 2.2 Durable Schema Boundary
- **Single JSON Objects:** `manifest.json`, `pulse.json`, `crisis.json` use `read_registry` for atomic migration.
- **JSONL Streams:** `findings.log`, `audit.log` perform line-level migration during record iteration to preserve append-only integrity.
- **Excluded:** Markdown files (`Tzz.md`) are treated as human-readable documents/templates and do not participate in formal schema migration.

### 2.3 Interface Contracts (RE-29)
- `SchemaMigration`: trait defining `from_version()`, `to_version()`, and `up(Value) -> Result<Value>`.
- `MigrationEngine`: struct managing registration and execution of migration chains.

### 2.4 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- Registry Filesystem: Trait: `RegistryReader` (Refactored from existing static methods) | Real impl: `crate::registry::FileRegistryReader`.
- Furnace Process Management: Trait: `FurnaceManager` | Real impl: `crate::launcher::RealFurnaceManager`.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- Missing Version: GIVEN a JSON artifact without a `schema_version`, WHEN the engine runs, THEN it SHALL treat it as "Version 0" and migrate accordingly.
- Mixed Version Stream: GIVEN a `findings.log` with entries from different schema versions, WHEN `read_findings` is called, THEN each entry SHALL be migrated in-memory to the current version.

### 3.2 Provable Properties (Invariants)
- P-1 (Unidirectional): Migrations SHALL only proceed in increasing version order.

## 4. SUCCESS CRITERIA
- Sequential migration from version 0 to current version succeeds without data loss.
- `forge-cli` launcher automatically aligns the background furnace process version.

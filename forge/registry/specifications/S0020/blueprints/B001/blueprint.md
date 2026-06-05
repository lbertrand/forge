# B001: Migration Engine & Version Alignment

## 1. OBJECTIVE
- INTENT: Implement the core migration logic and version handshake to protect the facility from bootstrap deadlocks.
- GOAL: Decouple the persisted state version from the binary version via dynamic up-conversion.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
The system introduces a `MigrationEngine` in `forge-core::registry`. It intercepts the raw JSON string during `read_manifest` and `read_task`, transforms it via a chain of `SchemaMigration` implementations, and passes the updated JSON to the standard `serde` deserializer.

### 2.2 Interface Contracts (RE-29)
- `SchemaMigration`: trait defining `from_version()`, `to_version()`, and `up(Value) -> Result<Value>`.
- `MigrationEngine`: struct managing registration and execution of migration chains.

### 2.3 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- Registry Filesystem: Trait: `RegistryReader` (Refactored from existing static methods) | Real impl: `crate::registry::FileRegistryReader` | Test double: `crate::registry::MockRegistryReader`
- Furnace Process Management: Trait: `FurnaceManager` | Real impl: `crate::launcher::RealFurnaceManager` | Test double: `crate::launcher::MockFurnaceManager`

### 2.4 Hyrum's Law Awareness
- Field preservation: The migration engine preserves unknown fields (Forward Compatibility), which may lead to older binaries seeing "future state" that they shouldn't depend on.

### 2.5 External Dependencies (RE-35)
- `serde_json`: standard library for JSON manipulation in the project.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- Missing Version: GIVEN a JSON object without a `schema_version`, WHEN the engine runs, THEN it SHALL treat it as "Version 0" and migrate accordingly.
- Version Mismatch (Furnace): GIVEN a running furnace with version "0.1.0", WHEN a "0.2.0" CLI connects, THEN the CLI SHALL restart the furnace.

### 3.2 Provable Properties (Invariants)
- P-1 (Unidirectional): Migrations SHALL only proceed in increasing version order.

## 4. SUCCESS CRITERIA
- Sequential migration from version 0 to current version succeeds without data loss.
- `forge-cli` launcher automatically aligns the background furnace process version.

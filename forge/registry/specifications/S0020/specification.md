# S0020: Robust Schema Evolution & Multi-Stage Migrations

## 1. STATEMENT OF INTENT
- **INTENT:** Establish a generic, durable architecture for Registry Schema Evolution to ensure the Forge binary remains forward and backward compatible with persisted state.
- **SCOPE:** Upgrades to `forge-core/src/registry` for versioned data structures, lazy JSON up-conversion, and binary version alignment in the launcher.
- **GOAL:** Prevent "Bootstrap Deadlocks" and state corruption when deploying new Forge binaries by guaranteeing that older Registry files can be safely read and managed.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Versioned Artifacts
- Ubiquitous: The system SHALL include a semantic `schema_version` field on all durable Registry artifacts (`manifest.json`, `Tzz.md`, `pulse.json`).

### 2.2 Lazy Up-Conversion
- Event-Driven: WHEN the system reads a Registry artifact with a `schema_version` older than the binary's target version, THEN the system SHALL execute a sequence of `UpConverter` routines to transform the JSON object into the target version *before* deserialization.

### 2.3 Forward Compatibility
- Ubiquitous: The system SHALL use `#[serde(default)]` and `#[serde(skip_serializing_if)]` for new fields to ensure older binaries can parse newer schemas.

### 2.4 Binary Alignment
- Ubiquitous: The `forge-cli` launcher SHALL verify that the running `furnace-mcp` version matches the client's binary version and restart it if misaligned.

## 3. TECHNICAL DESIGN (RE-24)
- Architecture: Introduces a `MigrationEngine` interceptor in the Registry I/O module to perform pre-deserialization JSON transformations.
- Strategy: Use multi-stage migration (Deprecate -> Remove) for any breaking schema changes.

## 4. SUCCESS CRITERIA
- Binary Drift Recovery: CLI successfully restarts a misaligned Furnace.
- Lazy Migration: Older manifest files are successfully read and migrated in-memory.
- 100% Line Coverage for `MigrationEngine` in Pure Core.

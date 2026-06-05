# S0020: Robust Schema Evolution & Multi-Stage Migrations

## 1. STATEMENT OF INTENT
- INTENT: Establish a generic, durable architecture for Registry Schema Evolution to ensure the Forge binary remains forward and backward compatible with persisted state.
- SCOPE: Upgrades to `forge-core/src/registry` for versioned data structures, lazy JSON up-conversion, and binary version alignment in the launcher.
- GOAL: Prevent "Bootstrap Deadlocks" and state corruption when deploying new Forge binaries by guaranteeing that older Registry files can be safely read and managed.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Versioned Artifacts
- Ubiquitous: The system SHALL include a semantic `schema_version` field on all durable Registry artifacts (`manifest.json`, `Tzz.md`, `pulse.json`).
- Ubiquitous: The registry I/O layer SHALL parse the `schema_version` before deserialization into internal structs.

### 2.2 Lazy Up-Conversion
- Event-Driven: WHEN the system reads a Registry artifact with a `schema_version` older than the binary's target version, THEN the system SHALL execute a sequence of `UpConverter` routines to transform the JSON object into the target version *before* deserialization.
- State-Driven: WHILE an artifact remains in an older version format, the system SHALL only persist it back to disk in the updated format if a modification occurs (lazy migration).

### 2.3 Forward Compatibility
- Ubiquitous: The system SHALL use `#[serde(default)]` and `#[serde(skip_serializing_if)]` for new fields to ensure older binaries can parse newer schemas without crashing.
- Event-Driven: WHEN an unrecognized field is encountered during deserialization, THEN the system SHALL ignore it rather than failing.

### 2.4 Binary Alignment
- Ubiquitous: The `forge-cli` launcher SHALL verify that the running `furnace-mcp` version matches the client's binary version.
- Event-Driven: WHEN the launcher detects a version mismatch between the CLI and the running Furnace, THEN it SHALL gracefully shut down the stale Furnace and spawn the aligned version.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Lazy Migration Trace: GIVEN a manifest from an older version, WHEN read by a newer binary, THEN the audit log SHALL record the migration event.
- Circular Dependency: GIVEN a migration chain, WHEN two versions attempt to migrate to each other, THEN the engine SHALL detect the loop and halt.
- Unrecognized Version: GIVEN a manifest with a future version higher than the binary, THEN the system SHALL reject the file as "Unsupported Future State."

### 3.2 Provable Properties (Invariants)
- P-1 (Idempotency): Multiple migration passes over the same JSON object SHALL result in the same final target-state Value.
- P-2 (No-Loss): Transformations SHALL preserve all user-defined fields and values unless they are explicitly targeted for removal in a multi-stage migration.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Automatic merging of conflicting schema changes between branches.
- Non-Goal: Support for non-JSON Registry artifacts.

### 4.2 Technical Constraints (RE-35)
- `serde_json`: Primary library for JSON manipulation and Value transformation.

### 4.3 Architectural Rationale
- Selected Approach: Dynamic JSON-to-JSON transformation before struct deserialization.
- Alternatives Considered: 1. Manual version matching in struct definitions (Too verbose, leads to "field-bloat"). 2. External migration scripts (Too risky for a self-hosted tool).
- Expected Consequences: Slight increase in initial I/O latency due to JSON-Value round-trip; significantly lower risk of bootstrap deadlocks.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- Binary Drift Recovery: CLI successfully restarts a misaligned Furnace.
- Lazy Migration: Older manifest files are successfully read and migrated in-memory without data loss.
- 100% Line Coverage for `MigrationEngine` in Pure Core.

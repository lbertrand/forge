# S0020: Robust Schema Evolution & Multi-Stage Migrations

## 1. STATEMENT OF INTENT
- INTENT: Establish a generic, durable architecture for Registry Schema Evolution to ensure the Forge binary remains forward and backward compatible with persisted state.
- SCOPE: Upgrades to `forge-core/src/registry` for versioned JSON artifacts and line-level log migration.
- GOAL: Prevent "Bootstrap Deadlocks" and state corruption when deploying new Forge binaries by guaranteeing that older Registry files can be safely read and managed.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Versioned Artifacts
- Ubiquitous: The system SHALL include a semantic `schema_version` field on all durable JSON Registry artifacts (`manifest.json`, `pulse.json`, `crisis.json`).
- Ubiquitous: The registry I/O layer SHALL parse the `schema_version` before deserialization into internal structs.

### 2.2 Lazy Up-Conversion
- Event-Driven: WHEN the system reads a JSON Registry artifact with a `schema_version` older than the binary's target version, THEN the system SHALL execute a sequence of `UpConverter` routines to transform the JSON object into the target version *before* deserialization.

### 2.3 Log Stream Migration (JSONL)
- Ubiquitous: The system SHALL include a `schema_version` field within every individual entry of JSONL log streams (`findings.log`, `audit.log`).
- Event-Driven: WHEN a log entry is read with an older `schema_version`, THEN the system SHALL migrate that specific entry in-memory before processing.

### 2.4 Forward Compatibility
- Ubiquitous: The system SHALL use `#[serde(default)]` and `#[serde(skip_serializing_if)]` for new fields to ensure older binaries can parse newer schemas without crashing.
- Event-Driven: WHEN an unrecognized field is encountered during deserialization, THEN the system SHALL ignore it rather than failing.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Lazy Migration Trace: GIVEN a manifest from an older version, WHEN read by a newer binary, THEN the findings log SHALL record the migration event.
- Circular Dependency: GIVEN a migration chain, WHEN two versions attempt to migrate to each other, THEN the engine SHALL detect the loop and halt.

### 3.2 Provable Properties (Invariants)
- P-1 (Idempotency): Multiple migration passes over the same JSON object SHALL result in the same final target-state Value.
- P-2 (No-Loss): Transformations SHALL preserve all user-defined fields and values unless they are explicitly targeted for removal in a multi-stage migration.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Automatic merging of conflicting schema changes between branches.
- Non-Goal: **Versioning of Markdown files (Tzz.md).** These are treated as templates; structured metadata evolution SHALL occur in the Manifest ledger.

### 4.2 Technical Constraints (RE-35)
- `serde_json`: Primary library for JSON manipulation and Value transformation.

## 5. SUCCESS CRITERIA
- Binary Drift Recovery: CLI successfully restarts a misaligned Furnace.
- Lazy Migration: Older manifest/pulse files are successfully read and migrated in-memory without data loss.
- 100% Line Coverage for `MigrationEngine` in Pure Core.

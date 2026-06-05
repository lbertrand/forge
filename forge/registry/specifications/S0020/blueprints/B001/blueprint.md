# B001: Migration Engine & Version Alignment

## 1. OBJECTIVE
- INTENT: Implement the core migration logic and version handshake to protect the facility from bootstrap deadlocks.
- GOAL: Decouple the persisted state version from the binary version via dynamic up-conversion.

## 2. TECHNICAL DESIGN (RE-28, RE-29)
- Pure Core: `MigrationEngine` trait and implementation.
- Effectful Shell: `RegistryReader` with interceptor and `Launcher` with version check.

## 3. BDD SCENARIOS (RE-20)
- GIVEN a version 0.1.0 manifest, WHEN read by 0.2.0 binary, THEN it is migrated in-memory.
- GIVEN a misaligned furnace, WHEN launched by forge-cli, THEN the furnace is restarted.

# B001: Agnostic Facility Assets

## 1. OBJECTIVE
- INTENT: Design the file hierarchy and CLI logic to support the "Semantic Facility" pattern.
- GOAL: Zero redundant context in prompts and personas while maintaining automatic philosophy loading.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
The reorganization moves from a flat `forge/` structure to a grouped `forge/assets/` structure.
- `forge/assets/facility.md`: Contains philosophy + index.
- `forge/assets/protocol.md`: Contains mandates.
- `forge/assets/agents/`: Contains procedural personas.

### 2.2 Interface Contracts (RE-29)
- **Prompt Contract**: The CLI prompt SHALL only reference `forge/assets/agents/<role>.md` and NOT global philosophy/protocol files.
- **Bootstrap Contract**: `bootstrap()` and `evolve()` SHALL ensure `GEMINI.md` and `AGENTS.md` in the root are symbolic links to `forge/assets/facility.md`.

### 2.3 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- **File System Operations**: Handled via `std::fs` and `std::os::unix::fs`. Mocked in `init/tests.rs`.

### 2.5 External Dependencies (RE-35)
- `std::os::unix::fs::symlink`: Used for platform-specific symlink creation on Darwin/Linux.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- [Bootstrap Re-run]: GIVEN an existing `FORGE.md` WHEN `forge init` is run THEN it SHALL be migrated to `forge/assets/facility.md` and replaced by a symlink from root `GEMINI.md`.

### 3.2 Provable Properties (Invariants)
- P-1: Every persona file MUST be reachable via `read_file` from the path provided in `facility.md`.

## 4. SUCCESS CRITERIA
- `cargo test --package forge-core --lib init::tests` passes.
- `cargo test --package forge-cli --lib commands::work::worker::executor::types::tests` passes.

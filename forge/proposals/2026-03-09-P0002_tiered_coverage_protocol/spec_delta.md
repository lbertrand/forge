# Spec Delta: Tiered Coverage (P0002)

## Target: `forge/protocol.md`

### Section 1. THE TEST-DRIVEN (TDD) PULSE

**Old RE-4:**
* **RE-4 (Quality Assurance):** **The Smith** shall maintain 100% line coverage for all modules in the `src/` directory and ensure that all tests are **Hermetic** (isolated and deterministic).

**New RE-4:**
* **RE-4 (Quality Assurance):** **The Smith** shall maintain **100% line coverage for all modules in the Pure Core** (`crates/*/src/pure/`). For the **Effectful Shell** (CLI, I/O, Networking), the Smith shall maintain a minimum of **95% aggregate line coverage**. Any remaining gaps in the Shell MUST be justified in the source code as "Pragmatic Exclusions." All tests must remain **Hermetic** (isolated and deterministic).

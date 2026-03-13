# B0007: VERIFIED MANUFACTURING ENFORCEMENT
Status: VERIFIED

## 1. OBJECTIVE
This blueprint defines the technical enforcement of the "Verified Manufacturing" protocols. It focuses on the refactoring of `forge-core` to establish a strict Pure Core vs. Effectful Shell boundary, the implementation of formal verification proofs for critical logic, and the hardening of the adversarial review pipeline.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
The system refactors `forge-core` to establish a strict boundary between the side-effect-free "Pure Core" and the "Effectful Shell." 
- **Purity Separation**: Identify and move deterministic logic (EARS parsing, Task state machine, dependency graph traversal) into `crates/forge-core/src/pure/`.
- **Effectful Shell**: Consolidate all I/O, Git, and Registry file operations into `crates/forge-core/src/shell/`.
- **Formal Verification**: Implement Kani proofs for Task state machine transitions and Registry dependency resolution. Implement Proptests for Registry JSON serialization/deserialization.
- **Purity Check**: Automated Auditor-level checks for forbidden imports (e.g., `std::fs`) in pure modules.

#### Pure Core Structure
```rust
pub mod pure {
    pub mod task_machine;
    pub mod ears_parser;
    pub mod graph_solver;
}
```

### 2.2 Provable Properties (Invariants)
- **P-1 (Purity Constraint)**: The system shall ensure that no module in `crates/forge-core/src/pure/` imports side-effecting standard library modules (std::fs, std::net, std::process, std::env).
- **P-2 (Deterministic State)**: The system shall ensure that the `TaskMachine` transition function is a pure function of its current state and the incoming finding.
- **P-3 (Total Dependency Coverage)**: The system shall ensure that the dependency resolver identifies 100% of promotable tasks in a single pass over the registry.

### 2.3 External Dependencies
- `kani`: Rust-based formal verification tool.
- `cargo-mutants`: Mutation testing tool.

## 3. BDD SCENARIOS (RE-31)
- **GIVEN** code in the Pure Core is modified **WHEN** the associated `#[kani::proof]` is not updated **THEN** the `cargo kani` command in the Auditor gate shall fail.
- **GIVEN** a module within the `pure/` namespace **WHEN** an agent attempts to import `std::fs` **THEN** the `PurityValidator` shall detect it and trigger a `ProtocolViolation` error.
- **GIVEN** an Inspector sub-agent session is initialized **WHEN** started by the Governor **THEN** the system shall ensure the `history` parameter is empty or restricted.

## 4. SUCCESS CRITERIA
- 100% of public methods in `forge_core::pure` are covered by formal proofs or property-based tests.
- Zero side-effecting imports in the Pure Core, verified by automated tooling.
- Mandatory adversarial review pipeline enforced for all specification-impacting changes.
- Cryptographic confirmation of context isolation for all Inspector-led reviews.

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0007-T01 | Audit forge-core for Impurity Leaks | COMPLETED |
| B0007-T02 | Refactor Task State Machine to Pure Core | COMPLETED |
| B0007-T03 | Refactor EARS Parser to Pure Core | COMPLETED |
| B0007-T04 | Refactor Dependency Resolver to Pure Core | COMPLETED |
| B0007-T05 | Implement Kani Harnesses for Task State Machine | COMPLETED |
| B0007-T06 | Implement Proptests for Registry Serialization | COMPLETED |
| B0007-T07 | Enforce Context Isolation in Subagent Tooling | COMPLETED |
| B0007-T08 | Implement automated Purity Check in Auditor | COMPLETED |

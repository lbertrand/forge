# B0007: VERIFIED MANUFACTURING ENFORCEMENT
Status: VERIFIED

## 1. ARCHITECTURAL ROLE
This blueprint defines the technical enforcement of the "Verified Manufacturing" protocols. It focuses on the refactoring of `forge-core` to establish a strict Pure Core vs. Effectful Shell boundary, the implementation of formal verification proofs for critical logic, and the hardening of the adversarial review pipeline.

## 2. VERIFICATION-FIRST DESIGN

### 2.1 Edge Case Catalog
- **Proof Invalidation:** A change in the Pure Core is not reflected in Kani proofs.
    - **GIVEN** a public method in `crates/forge-core/src/pure/`,
    - **WHEN** the code is modified without updating the associated `#[kani::proof]`,
    - **THEN** the `cargo kani` command in the Auditor gate SHALL fail and block the task integration.
- **Purity Violation:** 
    - **GIVEN** a module in the `pure/` namespace,
    - **WHEN** an agent attempts to import `std::fs`,
    - **THEN** the `PurityValidator` SHALL detect the forbidden pattern and trigger a `ProtocolViolation` error.
- **Adversarial Isolation:** 
    - **GIVEN** an Inspector sub-agent session,
    - **WHEN** the session is initialized,
    - **THEN** the `subagent` tool SHALL ensure the `history` parameter is empty or contains only the mandated specification snippet.

### 2.2 Provable Properties (Invariants)
- Ubiquitous: **Purity Enforcement:** The system shall ensure no module within the `forge_core::pure` namespace has imports or calls to `std::fs`, `std::net`, or other side-effecting standard library modules.
- Ubiquitous: **Proof Coverage:** The system shall ensure 100% of public methods in the Pure Core have at least one associated Property-Based Test (Proptest) or Formal Proof (Kani).
- Ubiquitous: **Adversarial Isolation:** The `subagent` tool the system shall ensure provides a cryptographic guarantee (or equivalent system log) that no conversation history was passed to an Adversary reviewer.

## 3. TECHNICAL DESIGN
- **Pure Core Extraction:**
 Identify and move deterministic logic (EARS parsing, Task state machine, dependency graph traversal) into `crates/forge-core/src/pure/`.
- **Effectful Shell Wrapping:** Consolidate all I/O, Git, and Registry file operations into `crates/forge-core/src/shell/`.
- **Kani Integration:** Implement Kani harnesses for the Task state machine transitions and the Registry dependency resolver.
- **Proptest Integration:** Implement property-based tests for EARS requirement mapping and Registry JSON serialization/deserialization.

## 4. DATA STRUCTURES & INTERFACES

### 4.1 Pure Core Interface
```rust
pub mod pure {
    pub mod task_machine;
    pub mod ears_parser;
    pub mod graph_solver;
}
```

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

# B0007: VERIFIED MANUFACTURING ENFORCEMENT
Status: VERIFIED

## 1. ARCHITECTURAL ROLE
This blueprint defines the technical enforcement of the "Verified Manufacturing" protocols. It focuses on the refactoring of `forge-core` to establish a strict Pure Core vs. Effectful Shell boundary, the implementation of formal verification proofs for critical logic, and the hardening of the adversarial review pipeline.

## 2. VERIFICATION-FIRST DESIGN

### 2.1 Edge Case Catalog
- Event-driven: When code in the Pure Core is modified without updating the associated `#[kani::proof]`, the `cargo kani` command in the Auditor gate shall fail and block the task integration.
- Event-driven: When an agent attempts to import `std::fs` in a module within the `pure/` namespace, the `PurityValidator` shall detect the forbidden pattern and trigger a `ProtocolViolation` error.
- Event-driven: When an Inspector sub-agent session is initialized by the Governor, the system shall ensure the `history` parameter is empty or contains only the mandated specification snippet.

### 2.2 Provable Properties (Invariants)
- Ubiquitous: The system shall ensure no module within the `forge_core::pure` namespace has imports or calls to `std::fs`, `std::net`, or other side-effecting standard library modules.
- Ubiquitous: The system shall ensure 100% of public methods in the Pure Core have at least one associated Property-Based Test (Proptest) or Formal Proof (Kani).
- Ubiquitous: The system shall ensure provides a cryptographic guarantee (or equivalent system log) that no conversation history was passed to an Adversary reviewer.

## 3. TECHNICAL DESIGN
- Ubiquitous: The system shall identify and move deterministic logic (EARS parsing, Task state machine, dependency graph traversal) into `crates/forge-core/src/pure/`.
- Ubiquitous: The system shall consolidate all I/O, Git, and Registry file operations into `crates/forge-core/src/shell/`.
- Ubiquitous: The system shall implement Kani harnesses for the Task state machine transitions and the Registry dependency resolver.
- Ubiquitous: The system shall implement property-based tests for EARS requirement mapping and Registry JSON serialization/deserialization.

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

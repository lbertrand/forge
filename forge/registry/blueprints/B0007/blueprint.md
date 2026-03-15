# B0007: VERIFIED MANUFACTURING ENFORCEMENT
Status: VERIFIED

## 1. OBJECTIVE
- INTENT: Technical enforcement of Verified Manufacturing protocols.
- SCOPE: Refactor forge-core to establish Pure Core vs. Effectful Shell boundary.
- GOAL: Support requirements of Specification S0007.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
- PURITY SEPARATION: Deterministic logic moved to crates/forge-core/src/pure/.
- EFFECTFUL SHELL: I/O, Git, and Registry operations moved to crates/forge-core/src/shell/.
- FORMAL VERIFICATION: Kani proofs for state machine and dependency resolution.
- PROPERTY TESTING: Proptests for Registry JSON serialization.
- PURITY CHECK: Auditor-level check for forbidden imports in pure modules.

#### Pure Core Structure
```rust
pub mod pure {
    pub mod task_machine;
    pub mod ears_parser;
    pub mod graph_solver;
}
```

### 2.2 Provable Properties (Invariants)
- P-1 (Purity Constraint): Pure modules shall not import side-effecting standard library modules.
- P-2 (Deterministic State): TaskMachine transition shall be a pure function of state and finding.
- P-3 (Dependency Coverage): Resolver shall identify 100% of promotable tasks in one pass.

### 2.3 External Dependencies
- kani: Formal verification tool.
- cargo-mutants: Mutation testing tool.

## 3. BDD SCENARIOS (RE-31)
- Proof Synchronization: GIVEN Pure Core modification, WHEN kani proof not updated, THEN cargo kani SHALL fail Auditor gate.
- Purity Violation: GIVEN pure module, WHEN agent attempts side-effecting import, THEN PurityValidator SHALL detect and trigger error.
- Context Isolation: GIVEN Inspector sub-agent initialization, WHEN started by Governor, THEN system SHALL ensure history is restricted.

## 4. SUCCESS CRITERIA
- Proof Coverage: 100% of public methods in forge_core::pure covered by formal proofs or property tests.
- Purity Enforcement: Zero side-effecting imports in Pure Core verified by automated tooling.
- Pipeline Enforcement: Adversarial review pipeline enforced for all specification-impacting changes.
- Isolation Verification: Confirmation of context isolation for Inspector-led reviews.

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

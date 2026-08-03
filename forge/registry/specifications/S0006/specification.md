# S0006: VERIFIED MANUFACTURING STRATEGY

## 1. STATEMENT OF INTENT
- INTENT: Formalize transformation of Forge into a Verified Manufacturing facility.
- SCOPE: Architect transition from standard development to mathematically provable, adversarial pipeline.
- GOAL: Enforce correctness via rigorous boundaries, formal proofs, and strict isolation of side-effects.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 Architectural Partitioning
- Ubiquitous: The system shall partition the codebase into side-effect-free Pure Core and Effectful Shell.
- Ubiquitous: The Pure Core shall contain all business logic, state machine transitions, and requirement mapping logic.
- Ubiquitous: The Effectful Shell shall manage atomic transactions, Git operations, and resource isolation.
- Ubiquitous: The system shall ensure pure modules do not have side-effecting imports or dependencies.

### 2.2 Adversarial Pipeline
- Ubiquitous: The system shall employ an Adversary (Inspector) and Critic (Auditor) for objective review.
- Ubiquitous: The system shall enforce a Fresh Context Mandate for all reviewer sub-agents.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- Partial Impurity: GIVEN a function in the Pure Core, WHEN it is executed, THEN it SHALL NOT rely on environment variables, system clocks, or any external global state.
- Proof Invalidation: GIVEN a logic change that passes unit tests, WHEN the formal verification pulse is triggered, THEN it SHALL also be verified against formal properties to ensure no regressions.
- Adversarial Drift: GIVEN a reviewer sub-agent launch, WHEN the context is assembled, THEN the system SHALL ensure the context is strictly limited to the specification and change set.

### 3.2 Provable Properties (Invariants)
- P-1 (Status Monotonicity): Task status transitions shall follow the authorized state machine defined in the Pure Core.
- P-2 (Registry Atomicity): Every Registry update shall be atomic and recoverable.
- P-3 (Deterministic Purity): All computations within the pure namespace shall be deterministic.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Extending Pure Core/Effectful Shell partitioning to `forge-cli` or `furnace-mcp` crates (B001 scope is limited to `forge-core`).
- Non-Goal: Consolidating existing effectful modules (`registry/`, `sync/`, `workspace/`, `transaction/`, `industrial/`, `sandbox/`, `process_manager/`, `init/`) into a single unified `shell/` directory — effectful code remains organized by pre-existing domain module; isolation is enforced by the Purity check, not by physical relocation.
- Non-Goal: Formal verification (Kani) coverage of the Effectful Shell — Kani proofs target only Pure Core state-machine and graph-solver logic.
- Non-Goal: Continuous/per-pulse mutation testing — `cargo-mutants` runs on-demand via the `mutation_testing` Quality Gate, not on every pulse.

### 4.2 Technical Constraints (RE-35)
- `cargo-kani`: formal verification harness; wired into the `formal_verification` Quality Gate (`cargo kani -p forge-core --target-dir target/kani`).
- `cargo-mutants`: mutation testing; invoked via `scripts/run_mutation_tests.py` in the `mutation_testing` Quality Gate.
- `proptest` (workspace dependency, v1.11): property-based testing for Registry JSON serialization and graph-solver logic.
- `walkdir` (existing dependency): directory traversal for the `PurityValidator` forbidden-pattern scan.

### 4.3 Architectural Rationale
- Selected Approach: Deterministic logic isolated under `crates/forge-core/src/pure/` (`audit`, `ears_parser`, `graph_solver`, `merge_engine`, `task_machine`); purity enforced via a manifest-configured directory scan (`PurityValidator`) that rejects forbidden patterns (`std::fs`, `std::net`, `std::process`, `std::env`, `Command::new`, `File::`, `println!`, `eprintln!`) rather than by relocating effectful code into a dedicated `shell/` module.
- Alternatives Considered: Physically relocating all effectful I/O, Git, and Registry logic into a new `crates/forge-core/src/shell/` module as sketched in Blueprint B001 — not adopted; existing domain modules were left in place to limit refactor blast radius and preserve SCALPEL modularity (S0009).
- Expected Consequences: Purity is a lint-time guarantee (pattern-matching on file content within `pure_directories`), not a compiler-enforced module boundary; new pure modules must be registered in `manifest.json`'s `purity.pure_directories` to be checked.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- Pure Core Centralization: 100% of critical facility logic is located within the Pure Core.
- Mutation Scoring: Aggregate Mutation Score for the Pure Core exceeds 90%.
- Formal Verification: Kani proofs are established and passing for all core state transitions.
- Adversarial Verification: All code changes are verified by Inspector and Auditor agents under the Fresh Context Mandate.

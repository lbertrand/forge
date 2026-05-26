# S0005: Decentralized Governance (Choreographic Mode)

## 1. STATEMENT OF INTENT
- INTENT: Define an alternative orchestration mode — HITL-Gated Choreography — where specialized agents operate as independent instances polling a shared Blackboard.
- SCOPE: Orchestration mode selection, shared Blackboard/lease mechanism, parallel task dispatch with Human-in-the-Loop review, and real-time observability.
- GOAL: Enable parallel task execution while preserving the safety and human-gated guarantees of the Forge.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Orchestration Mode Selection
- Ubiquitous: The facility SHALL support two modes: Synchronous (S0012) and Choreographic (S0005).
- Ubiquitous: The mode SHALL be selectable via `config.orchestration_mode` in `manifest.json`.

### 2.2 The Blackboard & Lease Mechanism
- Ubiquitous: In Choreographic Mode, the system SHALL use Registry JSON as a shared Blackboard.
- Ubiquitous: The system SHALL implement a Lease mechanism using `AtomicTransaction` to claim exclusive ownership of a task.
- Event-driven: When a lease expires without a status transition, the system SHALL release the task back to the floor.

### 2.3 Parallel Dispatch & HITL
- State-driven: While in Choreographic Mode, the Governor SHALL prompt the Director to spawn parallel Foreman instances for independent tasks.
- Ubiquitous: PROPOSED tasks SHALL be queued for batch Director review via `forge review`.

### 2.4 Observability (The Floor TUI)
- Ubiquitous: The system SHALL provide a `forge floor` TUI for real-time facility monitoring.
- Ubiquitous: The TUI SHALL visualize active leases, agent roles, and live pulse streams.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Parallel Race: GIVEN two agents polling simultaneously, WHEN they attempt to claim the same task, THEN the atomic lease mechanism SHALL ensure only one succeeds.
- Lease Ghosting: GIVEN an agent crash, WHEN the lease expires, THEN the system SHALL release the task automatically.

### 3.2 Provable Properties (Invariants)
- P-1 (Lease Uniqueness): No single task ID SHALL be active under more than one lease at any time.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Support for multi-user real-time concurrent editing without registry serialization.

### 4.2 Technical Constraints (RE-35)
- `AtomicTransaction` mechanism: Essential for lease safety.

### 4.3 Architectural Rationale
- Selected Approach: Blackboard architecture using Registry JSON.
- Alternatives Considered: 
  - **Synchronous Execution:** Safe but doesn't allow concurrency.
- Expected Consequences: Higher Registry I/O during polling.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- Concurrent Operation: Multiple instances operate on independent tasks without Registry corruption.
- Enforcement Reuse: 100% of S0012 enforcements (role gates, etc.) function correctly in Choreographic Mode.

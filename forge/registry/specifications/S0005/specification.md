# S0005: DECENTRALIZED GOVERNANCE (CHOREOGRAPHIC MODE)

## 1. STATEMENT OF INTENT
- INTENT: Define an alternative orchestration mode — HITL-Gated Choreography — where specialized agents operate as independent instances polling a shared Blackboard.
- GOAL: Enable parallel task execution while preserving the safety and human-gated guarantees of the Forge.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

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

## 5. SUCCESS CRITERIA
- Concurrent Operation: Multiple instances operate on independent tasks without Registry corruption.
- Enforcement Reuse: 100% of S0012 enforcement (role gates, etc.) function correctly in Choreographic Mode.

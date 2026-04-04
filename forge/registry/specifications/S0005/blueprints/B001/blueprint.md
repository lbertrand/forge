# B001: DECENTRALIZED GOVERNANCE (CHOREOGRAPHY)

## 1. OBJECTIVE
- INTENT: Transition the facility from centralized orchestration to a state-driven autonomous model.
- GOAL: Decouple agent execution from a singular master controller using the Registry as a shared "Blackboard".

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
- **BLACKBOARD SYNCHRONIZATION:** Specialized agents operate as autonomous, infinite-loop daemons that poll the Registry (Blackboard) for tasks matching their role domain.
- **ATOMIC LEASING:** Implementation of a `Lease` metadata structure in the task JSON, acquired and released using `AtomicTransaction` to prevent concurrent execution.
- **ROLE DOMAINS:** Formal definition of role-specific polling filters (e.g., Smith agents only claim tasks in READY status).
- **OBSERVABILITY LAYER:** Implementation of `forge floor`, a real-time terminal dashboard using the `ratatui` crate to visualize the state of the Blackboard.

### 2.2 Provable Properties (Invariants)
- P-1 (Lease Mutex): At most one AgentID SHALL hold an active Lease for any given TaskID at a single point in time.
- P-2 (Status Immutability): Tasks in COMPLETED or DEPRECATED status SHALL NOT be available for lease or further status transitions.
- P-3 (Domain Safety): Agents SHALL only transition tasks to statuses that fall within their assigned domain of responsibility.

## 3. BDD SCENARIOS (RE-31)

### 3.1 Edge Case Catalog
- **Lease Ghosting:** GIVEN an agent that crashes after acquiring a Lease, WHEN the expiry period elapses, THEN the system SHALL autonomously release the task back to the Blackboard.
- **Race for Work:** GIVEN two Smith agents polling the Registry simultaneously, WHEN they attempt to claim the same READY task, THEN the underlying transaction layer SHALL ensure only one acquisition succeeds.
- **Blackboard Corruption:** GIVEN a malformed or corrupted Registry JSON, WHEN an agent attempt to load the state, THEN the facility SHALL halt and mandate manual repair.

## 4. SUCCESS CRITERIA
- RE-28 Compliance: 100% of agent hand-offs are persisted via the pulse state on the Blackboard.
- Resilience: The facility maintains operation and recovers from individual agent crashes without data loss.
- Visibility: The `forge floor` TUI accurately reflects the global state of the facility with < 1s latency.

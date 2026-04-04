# S0005: DECENTRALIZED GOVERNANCE (CHOREOGRAPHY)

## 1. STATEMENT OF INTENT
- INTENT: Transition the facility from centralized process-spawning (Orchestration) to a state-driven autonomous model (Choreography).
- SCOPE: Utilization of the Registry as a shared "Blackboard" allowing specialized agents to operate as autonomous, infinite-loop daemons.
- GOAL: Enhance facility resilience and scalability by decoupling agent execution from a singular master controller.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 The Registry Blackboard & Role Domains
- Ubiquitous: The system SHALL use Registry JSON files as the singular shared Blackboard for state synchronization.
- Ubiquitous: Each agent role SHALL be assigned a specific domain of responsibility defined in the Registry.
- Ubiquitous: The system SHALL provide a time-bound Lease mechanism for roles to claim ownership of a specific task.
- Ubiquitous: The system SHALL ensure atomic file locking during all Blackboard update operations.
- Event-driven: When a task Lease expires without a status transition, the system SHALL release the task back to the floor.

### 2.2 Reactive Planning & Failure Physics
- State-driven: While a task is in STUCK status, Planner agents SHALL autonomously analyze errors and proposal refinements.
- Event-driven: When the Planner successfully refines a STUCK task, the system SHALL reset the `failure_count` and return the task to READY.
- Ubiquitous: Every failed loop iteration SHALL increment the `failure_count` recorded in the PulseContext.

### 2.3 Observability (The Floor TUI)
- Ubiquitous: The system SHALL provide a terminal-based UI (`forge floor`) for real-time facility monitoring.
- Ubiquitous: The TUI SHALL visualize the current Fleet State, Blackboard task distribution, and Live Pulse stream.

## 3. VERIFICATION-FIRST DESIGN (RE-5)

### 3.1 Edge Case Catalog
- Lease Ghosting: GIVEN an agent crashes after acquiring a Lease, WHEN the expiry period elapses, THEN the system SHALL release the task back to the floor.
- Circular Deadlock: GIVEN a circular dependency between tasks, WHEN the system polls for ready work, THEN the Planner SHALL detect the stall and report the deadlock.
- Status Flapping: GIVEN an agent repeatedly transitions a task between two statuses without progress, WHEN the failure threshold is hit, THEN the system SHALL transition the task to STUCK.
- Blackboard Inconsistency: GIVEN a corrupted Registry JSON file, WHEN an agent attempts to load the Registry, THEN the system SHALL halt and mandate diagnostic repair.

### 3.2 Provable Properties (Invariants)
- P-1 (Lease Mutex): At most one AgentID SHALL hold a valid Lease for any given TaskID at any single point in time.
- P-2 (Finality): COMPLETED and DEPRECATED statuses SHALL be immutable and their Leases permanently released.
- P-3 (Choreographic Safety): No agent SHALL transition a task to a status outside its assigned Role-Specific Domain.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Real-time event broadcasting (e.g., WebSockets or Pub/Sub). The facility relies on polling the file-based Blackboard.
- Non-Goal: Support for multi-node distributed clusters. The scope is limited to a single multi-crate workspace.
- Non-Goal: Automatic conflict resolution for simultaneous code edits across parallel workspaces (Handled via `forge merge`).

### 4.2 Technical Core (Technology Stack)
- **Blackboard:** File-based Registry (JSON) with `fs2` advisory locks.
- **Lease Mechanism:** Epoch-based timestamps in the Pulse state.
- **Monitoring:** `ratatui` for the `forge floor` visualization.
- **Persistence:** `AtomicTransaction` for all state updates.

### 4.3 Alternative Exploration (Divergent Thinking)
- **Path A: Message-Broker Choreography (NATS/Redis):** Using a dedicated message broker to signal state changes. 
    - *Discarded:* Increases infrastructure requirements and violates the "Genetic Code" principle of registry-first truth.
- **Path B: Blackboard (Blackboard) Model (Selected):** Sequential polling of a shared file-based state. 
    - *Rationale:* Aligns with current Git-centric workflows and provides a robust audit trail without requiring external running services.

## 5. SUCCESS CRITERIA
- Concurrent Operation: Multiple Smith agents can operate concurrently on different tasks without Registry corruption.
- Agent Traceability: 100% of Lease acquisitions and transitions are recorded in the facility audit logs.
- Resilience: The facility recovers automatically from agent crashes by timing out and releasing abandoned Leases.
- Performance: Registry polling overhead remains below 50ms per agent loop.

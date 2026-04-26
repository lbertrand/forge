# S0005: DECENTRALIZED GOVERNANCE (CHOREOGRAPHIC MODE)

## 1. STATEMENT OF INTENT
- INTENT: Define an alternative orchestration mode — HITL-Gated Choreography — where specialized agents operate as independent instances polling a shared Blackboard, enabling parallel task execution under Director supervision.
- RELATIONSHIP TO S0012: S0012 defines the Synchronous Gated Mode (one task at a time, Governor-sovereign, sequential HITL gates). S0005 defines the Choreographic Mode (multiple agents, parallel tasks, lease-based coordination). Both modes share the same enforcement foundation: S0012's `transition_task` state machine, role-gated access control, and scope isolation. S0005 adds a concurrency layer on top.
- PREREQUISITE: S0012 MUST be completed before S0005 implementation begins. All S0012 enforcement mechanisms (transition validation, role gates, scope gates) are assumed to be in place and are reused by the Choreographic Mode.
- SCOPE: Utilization of the Registry as a shared "Blackboard" allowing specialized agents to operate as parallel instances that claim work via time-bound leases, subject to Director approval for setiap spawn.
- GOAL: Enhance facility throughput and resilience by enabling parallel task execution while preserving the safety and human-gated guarantees established by S0012.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Orchestration Mode Selection
- Ubiquitous: The facility SHALL support two orchestration modes: Synchronous Gated (S0012) and HITL-Gated Choreography (S0005).
- Ubiquitous: The orchestration mode SHALL be selectable via a facility configuration field in `manifest.json` (`config.orchestration_mode`: `"synchronous"` | `"choreographic"`).
- Ubiquitous: The default orchestration mode SHALL be `"synchronous"` (S0012 behavior).
- Event-driven: When `forge work` is invoked, the Governor SHALL read the orchestration mode and dispatch accordingly.

### 2.2 The Registry Blackboard & Lease Mechanism
- Ubiquitous: In Choreographic Mode, the system SHALL use Registry JSON files as the singular shared Blackboard for state synchronization.
- Ubiquitous: The system SHALL provide a time-bound Lease mechanism for agents to claim exclusive ownership of a specific task.
- Ubiquitous: Leases SHALL be acquired and released using `AtomicTransaction` to prevent concurrent execution of the same task.
- Event-driven: When a task Lease expires without a status transition, the system SHALL release the task back to the floor.
- Ubiquitous: All status transitions in Choreographic Mode SHALL go through S0012's `transition_task` tool — the lease mechanism adds concurrency coordination, not an alternative state mutation path.

### 2.3 Parallel Task Dispatch
- State-driven: While the Governor is in Choreographic Mode, it SHALL prompt the Director to spawn multiple Foreman instances in parallel for independent READY tasks (tasks with no mutual dependencies).
- Ubiquitous: The Governor SHALL respect the `production_schedule` priority ordering when selecting tasks for parallel dispatch.
- Ubiquitous: The maximum number of concurrent Foreman instances SHALL be configurable via `config.max_concurrent_tasks`.
- Ubiquitous: Each Foreman instance SHALL operate in its own isolated Git Worktree, as in Synchronous Mode.

### 2.4 Reactive Planning & Failure Physics
- State-driven: While a task is in STUCK status, the Governor SHALL prompt the Director to spawn a Planner agent to analyze errors and propose refinements.
- Event-driven: When the Planner successfully refines a STUCK task, the system SHALL call `transition_task(STUCK → READY)` to return the task to the floor.
- Ubiquitous: Every failed loop iteration SHALL increment the `failure_count` recorded in the pulse state.

### 2.5 HITL Gates in Choreographic Mode
- Ubiquitous: PROPOSED tasks in Choreographic Mode SHALL be queued for batch Director review rather than blocking the production loop.
- Ubiquitous: The Governor SHALL present all PROPOSED tasks as a batch review list when the Director invokes `forge review` or when the production loop has no more READY tasks.
- Ubiquitous: The Director SHALL approve or rework each PROPOSED task individually, using the same `transition_task(PROPOSED → APPROVED)` or `transition_task(PROPOSED → READY)` mechanism from S0012.

### 2.6 Observability (The Floor TUI)
- Ubiquitous: The system SHALL provide a terminal-based UI (`forge floor`) for real-time facility monitoring.
- Ubiquitous: The TUI SHALL visualize the current Fleet State (active leases, agent roles), Blackboard task distribution, and Live Pulse stream.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Lease Ghosting: GIVEN an agent crashes after acquiring a Lease, WHEN the expiry period elapses, THEN the system SHALL release the task back to the floor.
- Parallel Race: GIVEN two Foreman instances polling the Registry simultaneously, WHEN they attempt to claim the same READY task, THEN `transition_task`'s `from_status` guard SHALL ensure only one succeeds.
- Circular Deadlock: GIVEN a circular dependency between tasks, WHEN the system polls for ready work, THEN the Governor SHALL detect the stall and report the deadlock.
- Status Flapping: GIVEN an agent repeatedly transitions a task between two statuses without progress, WHEN the failure threshold is hit, THEN the system SHALL transition the task to STUCK.
- Mode Switch: GIVEN a facility in Choreographic Mode with active leases, WHEN the Director switches to Synchronous Mode, THEN the system SHALL wait for all active leases to complete or expire before switching.

### 3.2 Provable Properties (Invariants)
- Ubiquitous: P-1 (Lease Mutex): At most one AgentID SHALL hold a valid Lease for any given TaskID at any single point in time.
- Ubiquitous: P-2 (Finality): COMPLETED and DEPRECATED statuses SHALL be immutable and their Leases permanently released.
- Ubiquitous: P-3 (Enforcement Reuse): All S0012 invariants (P-1 through P-7) SHALL hold in Choreographic Mode — the enforcement layer is shared, not duplicated.
- Ubiquitous: P-4 (Isolation): Parallel Foreman instances SHALL NOT access each other's Git Worktrees or task files.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Real-time event broadcasting (e.g., WebSockets or Pub/Sub). The facility relies on polling the file-based Blackboard.
- Non-Goal: Support for multi-node distributed clusters. The scope is limited to a single multi-crate workspace.
- Non-Goal: Automatic conflict resolution for simultaneous code edits across parallel workspaces (Handled via `forge merge`).
- Non-Goal: Replacing S0012's Synchronous Mode. Both modes coexist; the Director chooses.

### 4.2 Technical Deviations (Technology Stack) (RE-35)
- **Blackboard:** File-based Registry (JSON) with `fs2` advisory locks.
- **Lease Mechanism:** Epoch-based timestamps in the Pulse state, acquired via `AtomicTransaction`.
- **Concurrency:** S0012's `transition_task` with `from_status` guard provides optimistic concurrency control.
- **Monitoring:** `ratatui` for the `forge floor` visualization.
- **Persistence:** `AtomicTransaction` for all state updates.

### 4.3 Alternative Exploration (Divergent Thinking)
- **Path A: Message-Broker Choreography (NATS/Redis):** Using a dedicated message broker to signal state changes.
    - *Discarded:* Increases infrastructure requirements and violates the "Genetic Code" principle of registry-first truth.
- **Path B: Blackboard Model (Selected):** Polling of a shared file-based state with lease-based coordination.
    - *Rationale:* Aligns with current Git-centric workflows, reuses S0012's enforcement layer, and provides a robust audit trail without requiring external running services.

## 5. SUCCESS CRITERIA
- Concurrent Operation: Multiple Foreman instances can operate concurrently on independent tasks without Registry corruption.
- Enforcement Reuse: 100% of S0012's enforcement mechanisms (transition validation, role gates, scope gates) function correctly in Choreographic Mode.
- Agent Traceability: 100% of Lease acquisitions and transitions are recorded in the facility audit logs.
- Resilience: The facility recovers from agent crashes by timing out and releasing abandoned Leases.
- Performance: Registry polling overhead remains below 50ms per agent loop.
- Mode Switching: The Director can switch between Synchronous and Choreographic modes without data loss.

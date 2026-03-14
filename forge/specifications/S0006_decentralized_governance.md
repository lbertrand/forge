# S0006: DECENTRALIZED GOVERNANCE (CHOREOGRAPHY)
Status: IMPLEMENTATION

## 1. STATEMENT OF INTENT
- INTENT: Transition from centralized process-spawning (Orchestration) to state-driven model (Choreography).
- SCOPE: Utilize Registry as Industrial Floor to allow specialized agents to operate as autonomous, infinite-loop demons.
- GOAL: Enhance facility resilience and scalability.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 The Registry Floor & Role Domains
- Ubiquitous: The system shall use Registry JSON files as the Industrial Floor.
- Ubiquitous: Each agent role shall be assigned a specific domain.
- Ubiquitous: The system shall provide a mechanism for roles to Lease a task.
- Ubiquitous: The system shall ensure atomic file locking.
- Event-driven: When a task Lease expires without transition, the system shall release the task.
- Ubiquitous: The Foreman shall monitor the Registry for tasks in AUDITED status.
- Ubiquitous: The Foreman shall only transition gated tasks to APPROVED upon Director confirmation.

### 2.2 Reactive Planning & Failure Physics
- State-driven: While a task is STUCK, Planner agents shall autonomously analyze errors.
- Event-driven: When the Planner successfully refines a STUCK task, it shall reset the failure_count.
- Ubiquitous: Every failed loop iteration shall increment the failure_count.

### 2.3 Observability (The Control Tower)
- Ubiquitous: The system shall provide a TUI, forge floor, for real-time monitoring.
- Ubiquitous: The TUI shall visualize Fleet State, Blackboard State, and Live Pulse Stream.
- Event-driven: When a task requires manual sign-off, the TUI shall provide interactive prompts.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- Lease Ghosting: GIVEN an agent crashes after acquiring a Lease, WHEN the expiry period elapses, THEN the system SHALL release the task back to the floor.
- Race Condition: GIVEN two agents attempt to claim the same task simultaneously, WHEN the lock is requested, THEN the atomic mechanism SHALL ensure only one succeeds.
- Circular Deadlock: GIVEN a circular dependency between tasks, WHEN the system polls for ready work, THEN the Planner SHALL detect the stall and report the deadlock.
- Status Flapping: GIVEN an agent repeatedly transitions a task between two statuses without progress, WHEN the failure threshold is hit, THEN the system SHALL transition the task to STUCK.
- Blackboard Inconsistency: GIVEN a corrupted Registry JSON file, WHEN an agent attempt to load the Registry, THEN the system SHALL halt and mandate diagnostic repair.
- Thundering Herd: GIVEN multiple agents waking up simultaneously to poll the Registry, WHEN I/O contention occurs, THEN the system SHALL implement jitter or exponential backoff.

### 3.2 Provable Properties (Invariants)
- P-1 (Lease Mutex): At most one AgentID shall hold a valid Lease for any given TaskID.
- P-2 (Status Progress): Every status transition shall be recorded in the task's PulseContext.
- P-3 (Finality): COMPLETED status shall be immutable and its Lease permanently released.
- P-4 (Choreographic Safety): No agent shall transition a task to a status outside its assigned Role-Specific Domain.
- P-5 (Audit Integrity): Every Lease transaction shall be logged in the audit.log with a unique ID.

## 4. SUCCESS CRITERIA
- Audited Phase Reach: The facility can reach the AUDITED phase with the Governor as a simple role-launcher.
- Concurrent Operation: Multiple Smith agents can operate concurrently without Registry corruption.
- Agent Traceability: Traceability is maintained through Registry findings and audit log.
- TUI Visualization: The forge floor TUI correctly visualizes state and facilitates governance.

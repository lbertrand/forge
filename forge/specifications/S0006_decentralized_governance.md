# S0006: DECENTRALIZED GOVERNANCE (CHOREOGRAPHY)
Status: IMPLEMENTATION

## 1. STATEMENT OF INTENT
This specification defines the transition from a centralized process-spawning model (Orchestration) to a decentralized, state-driven model (Choreography). By utilizing the project Registry as the **Industrial Floor**, the facility removes the complexity of hierarchical process management and allows specialized agents to operate as autonomous, infinite-loop demons, ensuring greater resilience and scalability.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 The Registry Floor & Role Domains
- Ubiquitous: The system shall use the Registry JSON files as the "Industrial Floor" for shared work tracking and role transitions.
- Ubiquitous: Each agent role shall be assigned a specific domain (e.g., Analyst: VISION -> APPROVED; Smith: READY -> REVIEW; Inspector: REVIEW -> VERIFIED; Auditor: VERIFIED -> AUDITED).
- Ubiquitous: The system shall provide a mechanism for roles to Lease a task from the Floor, including an AgentID and expiry timestamp.
- Ubiquitous: The system shall ensure atomic file locking to prevent multiple agents from claiming the same task simultaneously.
- Event-driven: When a task Lease expires without a status transition, the system shall release the task back to the Floor.
- Ubiquitous: The Foreman role shall monitor the Registry for tasks in `AUDITED` status awaiting "Director Approval."
- Ubiquitous: The Foreman shall only transition gated tasks to `APPROVED` upon receiving explicit confirmation from the Director.

### 2.2 Reactive Planning & Failure Physics
- State-driven: While a task is `STUCK`, the Planner agents shall autonomously analyze the `last_error` and `findings` to attempt requirement refinement or dependency re-ordering.
- Event-driven: When the Planner successfully refines a `STUCK` task, it shall reset the `failure_count` and move the task back to `READY`.
- Ubiquitous: Every failed loop iteration shall increment the `failure_count` in the Task Context, transitioning to `STUCK` upon reaching a defined threshold.

### 2.3 Observability (The Control Tower)
- Ubiquitous: The system shall provide a Terminal User Interface (TUI), `forge floor`, for real-time facility monitoring.
- Ubiquitous: The TUI shall visualize the Fleet State (active agents/claims), Blackboard State (active tasks/lifecycles), and a Live Pulse Stream.
- Event-driven: When a task requires manual sign-off, the TUI shall provide interactive prompts (Approve/Reject/Replan) to the Director.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- **Lease Ghosting:** GIVEN an agent crashes after acquiring a Lease THEN the system must release the task after the Lease expiry period has elapsed.
- **Race Condition on Lease Acquisition:** GIVEN two agents attempt to claim the same task simultaneously THEN the atomic locking mechanism must ensure only one agent succeeds.
- **Circular Dependency Deadlock:** GIVEN two or more tasks are mutually waiting on each other THEN the Planner or Overseer must detect the stall and report the deadlock.
- **Status Flapping:** GIVEN an agent repeatedly transitions a task between two statuses without progress THEN the failure count must increment and eventually trigger a `STUCK` transition.
- **Blackboard Inconsistency:** GIVEN a Registry JSON corruption or partial write THEN the system must halt and require diagnostic repair or manual restoration.
- **Thundering Herd:** GIVEN multiple agents waking up simultaneously to poll the Registry THEN the system must implement jitter or exponential backoff to manage I/O contention.

### 3.2 Provable Properties (Invariants)
- **P-1 (Lease Mutex):** At most one AgentID shall hold a valid Lease for any given TaskID at any point in time.
- **P-2 (Status Progress):** Every status transition initiated by an agent shall be recorded in the task's `PulseContext`.
- **P-3 (Finality):** Once a task reaches `COMPLETED` status, its status shall be immutable and its Lease shall be permanently released.
- **P-4 (Choreographic Safety):** No agent shall transition a task to a status that is not within its assigned Role-Specific Domain.
- **P-5 (Audit Integrity):** Every Lease acquisition and release shall be logged in the `audit.log` with a unique transaction ID.

## 4. SUCCESS CRITERIA
- The facility can reach the `AUDITED` phase with the Governor acting only as a simple role-launcher.
- Multiple Smith agents can operate concurrently without task collision or Registry corruption.
- Agent traceability is maintained solely through Registry findings, checkpoints, and the unified audit log.
- The `forge floor` TUI correctly visualizes the real-time state of the facility and facilitates interactive governance.

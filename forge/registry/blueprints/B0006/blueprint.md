# B0006: DECENTRALIZED GOVERNANCE (CHOREOGRAPHY)
Status: IMPLEMENTATION

## 1. ARCHITECTURAL ROLE
This blueprint defines the transition from a centralized process-spawning model (Orchestration) to a decentralized, state-driven model (Choreography). By utilizing the project Registry as the **Industrial Floor**, the facility removes the complexity of hierarchical process management and allows specialized agents to operate as autonomous, infinite-loop agents.

## 2. VERIFICATION-FIRST DESIGN

### 2.1 Edge Case Catalog
- Event-driven: When an agent process terminates without releasing a Lease, the system shall allow another agent to claim the task only after the `expiry_secs` has passed.
- Event-driven: When two agents attempt to `acquire_lease` for the same task in the same registry transaction, the system shall ensure only one succeeds and the other receives a `LeaseConflict` error.
- Event-driven: When the `graph_solver` detects a circular dependency between tasks, the system shall mark both tasks as `STUCK` with a `CircularDependency` report.

### 2.2 Provable Properties (Invariants)
- Ubiquitous: The system shall ensure at most one AgentID holds a valid Lease for any given TaskID at any point in time.
- Ubiquitous: The system shall ensure every status transition initiated by an agent is recorded in the task's `PulseContext`.
- Ubiquitous: The system shall ensure once a task reaches COMPLETED status, its status is immutable and its Lease is permanently released.
- Ubiquitous: The system shall ensure no agent transitions a task to a status that is not within its assigned Role-Specific Domain.

## 3. TECHNICAL DESIGN
- Ubiquitous: The system shall implement atomic Lease acquisition and release.
- Ubiquitous: The system shall implement the event-driven polling loop for specialized agents.
- Ubiquitous: The system shall implement the transition from STUCK to DEAD-LETTER or RE-PLAN.
- Ubiquitous: The system shall implement the observability layer (TUI).

## 4. DATA STRUCTURES & INTERFACES

### 4.1 Task Lease
```json
{
  "agent_id": "string",
  "expiry_secs": "u64",
  "held_at": "u64"
}
```

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0006-T01 | Implement Task Leasing (Mutex) Logic | COMPLETED |
| B0006-T02 | Implement Facility Heartbeat (Idle Polling) | PENDING |
| B0006-T03 | Implement Autonomous Escalation (Governor-to-Planner) | COMPLETED |
| B0006-T04 | Implement Priority-Driven Orchestration and Emergency Escalation | PENDING |
| B0006-T05 | Implement Recursive Vision escalation (Planner-to-Analyst) | PENDING |
| B0006-T06 | Implement autonomous Governor activation trigger | PENDING |
| B0006-T07 | Implement Task Status Leasing in Registry | PENDING |
| B0006-T08 | Implement Role-Specific Polling Domains | PENDING |

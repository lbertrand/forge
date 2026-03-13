# B0006: DECENTRALIZED GOVERNANCE (CHOREOGRAPHY)
Status: IMPLEMENTATION

## 1. OBJECTIVE
This blueprint defines the transition from a centralized process-spawning model (Orchestration) to a decentralized, state-driven model (Choreography). By utilizing the project Registry as the **Industrial Floor**, the facility removes the complexity of hierarchical process management and allows specialized agents to operate as autonomous, infinite-loop agents.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
The system shifts from an active orchestrator to a passive registry where agents compete for leases. 
- **Atomic Lease Acquisition**: The system shall implement atomic Lease acquisition and release.
- **Event-Driven Polling**: Specialized agents will operate in an event-driven polling loop.
- **State Transitions**: Implementation of transitions from STUCK to DEAD-LETTER or RE-PLAN.
- **Observability**: Implementation of the observability layer (TUI).

#### Lease Data Structure
```json
{
  "agent_id": "string",
  "expiry_secs": "u64",
  "held_at": "u64"
}
```

### 2.2 Provable Properties (Invariants)
- **P-1 (Exclusive Ownership)**: The system shall ensure at most one AgentID holds a valid Lease for any given TaskID at any point in time.
- **P-2 (Traceable Transitions)**: The system shall ensure every status transition initiated by an agent is recorded in the task's `PulseContext`.
- **P-3 (Post-Completion Released)**: The system shall ensure once a task reaches COMPLETED status, its status is immutable and its Lease is permanently released.
- **P-4 (Domain Integrity)**: The system shall ensure no agent transitions a task to a status that is not within its assigned Role-Specific Domain.

### 2.3 External Dependencies
- None

## 3. BDD SCENARIOS (RE-31)
- **GIVEN** an agent process terminates without releasing a Lease **WHEN** the `expiry_secs` has passed **THEN** the system shall allow another agent to claim the task.
- **GIVEN** two agents attempt to `acquire_lease` for the same task **WHEN** they are in the same registry transaction **THEN** the system shall ensure only one succeeds and the other receives a `LeaseConflict` error.
- **GIVEN** the `graph_solver` detects a circular dependency between tasks **WHEN** scanning the registry **THEN** the system shall mark both tasks as `STUCK` with a `CircularDependency` report.

## 4. SUCCESS CRITERIA
- Successful implementation of atomic lease acquisition and release logic.
- Specialized agents operating autonomously via the event-driven polling loop.
- Observability layer (TUI) accurately reflecting the decentralized state.
- Proven enforcement of task status immutability once COMPLETED.

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0006-T01 | Implement Task Leasing (Mutex) Logic | COMPLETED |
| B0006-T02 | Implement Facility Heartbeat (Idle Polling) | READY |
| B0006-T03 | Implement Autonomous Escalation (Governor-to-Planner) | COMPLETED |
| B0006-T04 | Implement Priority-Driven Orchestration and Emergency Escalation | PENDING |
| B0006-T05 | Implement Recursive Vision escalation (Planner-to-Analyst) | PENDING |
| B0006-T06 | Implement autonomous Governor activation trigger | PENDING |
| B0006-T07 | Implement Task Status Leasing in Registry | READY |
| B0006-T08 | Implement Role-Specific Polling Domains | PENDING |

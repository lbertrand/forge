# B0006: DECENTRALIZED GOVERNANCE (CHOREOGRAPHY)
Status: IMPLEMENTATION

## 1. OBJECTIVE
- INTENT: Transition from centralized orchestration to state-driven choreography.
- SCOPE: Utilize project Registry as Industrial Floor to remove hierarchical complexity.
- GOAL: Support requirements of Specification S0006.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
- LEASING: Implement atomic Lease acquisition and release on Registry Floor.
- POLLING: Event-driven polling loops for specialized agents.
- TRANSITIONS: Implementation of STUCK, DEAD-LETTER, and RE-PLAN transitions.
- OBSERVABILITY: Real-time TUI layer for monitoring and governance.

#### Lease Data Structure
```json
{
  "agent_id": "string",
  "expiry_secs": "u64",
  "held_at": "u64"
}
```

### 2.2 Provable Properties (Invariants)
- P-1 (Exclusive Ownership): At most one AgentID holds a valid Lease for a TaskID.
- P-2 (Traceable Transitions): Status transitions recorded in task PulseContext.
- P-3 (Post-Completion Released): COMPLETED tasks are immutable and leases released.
- P-4 (Domain Integrity): Agents transition tasks only within their Role-Specific Domain.

### 2.3 External Dependencies
- None

## 3. BDD SCENARIOS (RE-31)
- Lease Expiry: GIVEN agent crashes without release, WHEN expiry period elapses, THEN system SHALL allow new claim.
- Lease Conflict: GIVEN two agents attempt claim, WHEN in same transaction, THEN system SHALL ensure only one succeeds.
- Graph Deadlock: GIVEN circular dependency detected, WHEN scanning Registry, THEN system SHALL mark tasks STUCK.

## 4. SUCCESS CRITERIA
- Mutex Logic: Successful implementation of atomic lease acquisition.
- Autonomous Polling: Specialized agents operating autonomously via event loop.
- TUI Visualization: Observability layer accurately reflects decentralized state.
- Status Finality: Proven enforcement of status immutability once COMPLETED.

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

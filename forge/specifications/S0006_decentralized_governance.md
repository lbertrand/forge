# S0006: DECENTRALIZED GOVERNANCE (CHOREOGRAPHY)
Status: IMPLEMENTATION

## 1. STATEMENT OF INTENT
This specification defines the transition from a centralized process-spawning model (Orchestration) to a decentralized, state-driven model (Choreography). By utilizing the project Registry as the **Industrial Floor**, the facility removes the complexity of hierarchical process management and allows specialized agents to operate as autonomous, infinite-loop demons.

## 2. CORE CONCEPTS

### 2.1 The Registry as the Industrial Floor
The Registry JSON files shall serve as the **Industrial Floor**. It is the shared space where work is placed, tracked, and transitioned between roles.
- **Roles** watch for specific `TaskStatus` transitions on the Floor.
- **Roles** act only on tasks they are specialized to handle.
- **Governance** is achieved through the emergent behavior of independent roles interacting with the Floor.

### 2.2 Role-Specific Domains
Each agent role is assigned a specific domain within the Registry Floor:
- **Analyst:** Syncs abstract intent with `S0000` Product Vision. Transitions `VISION` -> `APPROVED`.
- **Planner (Facility):** Transitions Blueprints and Tasks from `PENDING` -> `READY`. Monitors `STUCK` tasks for remediation.
- **Smith:** Transitions tasks `READY` -> `IN_PROGRESS` -> `REVIEW`.
- **Inspector:** Transitions `REVIEW` -> `VERIFIED` (Technical validation: Gates).
- **Auditor:** Transitions `VERIFIED` -> `AUDITED` (Governance validation: Protocol).
- **Foreman (Director Liaison):** Transitions `AUDITED` -> `APPROVED` via interactive Director sign-off.
- **Chief:** Transitions `APPROVED` -> `INTEGRATING` -> `COMPLETED` (Main branch integration).
- **Janitor:** Pruning of integrated worktrees and log rotation.

### 2.3 Failure Physics & Escalation
Autonomous roles must maintain the facility's existing safety protocols:
- **Failure Counting:** Every failed loop iteration increments the `failure_count` in the Task Context.
- **Auto-Stagnation:** Upon reaching a threshold (default: 3), the agent shall transition the task to `STUCK`.
- **Floor Intervention:** The Foreman loop identifies `STUCK` tasks and presents them to the Director for prioritization (Retry, Re-plan, or Dead-Letter).
- **DLQ Escalation:** Tasks moved to `DEAD-LETTER` are ignored by all autonomous roles until manually reset by the Director.

## 3. FUNCTIONAL REQUIREMENTS (EARS)

### 3.1 Task Leasing (Concurrency Control)
- Ubiquitous: The system shall provide a mechanism for roles to **Lease** a task from the Floor.
- Ubiquitous: A Lease shall contain the `AgentID` and `expiry_secs`.
- Ubiquitous: The system shall ensure that only one agent can Lease a task at any given time using atomic file locking (RE-2).
- Event-driven: When a task Lease expires without a status transition, the system shall release the task back to the Floor.

### 3.2 The Foreman (Liaison) Persona
- Ubiquitous: The system shall provide a Foreman role specifically designed to monitor the Registry for tasks awaiting "Director Approval."
- Ubiquitous: When a task reaches `AUDITED` status, the Foreman shall present a summary of the `Findings` and `ReviewPackage` to the Director.
- Ubiquitous: The Foreman shall only transition gated tasks to `APPROVED` upon receiving explicit confirmation from the Director.

### 3.3 Reactive Planning
- State-driven: While a task is `STUCK`, the **Planner** agents shall autonomously analyze the `last_error` and `findings` to attempt requirement refinement or dependency re-ordering.
- Event-driven: When the Planner successfully refines a `STUCK` task, it shall reset the `failure_count` and move the task back to `READY`.

## 4. VERIFICATION-FIRST DESIGN

### 4.1 Edge Case Catalog
- **Lease Ghosting:** An agent crashes after acquiring a Lease, leaving the task locked until expiry.
- **Race Condition on Lease Acquisition:** Two agents attempting to claim the same task at the exact same millisecond.
- **Circular Dependency Deadlock:** Two or more tasks in a PENDING state waiting on each other, causing the entire Floor to stall.
- **Status Flapping:** An agent repeatedly transitioning a task between two statuses (e.g., READY <-> IN_PROGRESS) without making progress.
- **Blackboard Inconsistency:** A JSON corruption or partial write leading to an unreadable Registry state for all agents.
- **Thundering Herd:** Multiple agents waking up simultaneously to poll the Registry, causing high I/O contention.

### 4.2 Provable Properties (Invariants)
- **Lease Mutex:** At most one AgentID shall hold a valid Lease for any given TaskID at any point in time.
- **Status Progress:** Every status transition initiated by an agent shall be recorded in the task's `PulseContext`.
- **Finality:** Once a task reaches COMPLETED status, its status shall be immutable and its Lease shall be permanently released.
- **Choreographic Safety:** No agent shall transition a task to a status that is not within its assigned Role-Specific Domain.
- **Audit Integrity:** Every Lease acquisition and release shall be logged in the `audit.log` with a unique transaction ID.

## 5. OBSERVABILITY (THE CONTROL TOWER)

### 4.1 Terminal User Interface (TUI)
- Ubiquitous: The system shall provide a high-performance TUI (`forge floor`) for real-time facility monitoring.
- Ubiquitous: The TUI shall visualize the **Fleet State** (which agents are active and what they are claiming).
- Ubiquitous: The TUI shall visualize the **Blackboard State** (active tasks and their lifecycle positions).
- Ubiquitous: The TUI shall provide a **Live Pulse Stream** by tailing the unified pulse log.

### 4.2 Interactive Governance
- Ubiquitous: The TUI shall serve as the primary interface for the **Foreman** role to elicit Director approval.
- Event-driven: When a task requires manual sign-off, the TUI shall provide interactive prompts (e.g., Approve/Reject/Replan) to the Director.

## 5. ARCHITECTURAL IMPACT
- **Reduces Complexity:** Removes the need for the `Governor` to manage child processes, timeout logic, and extension injection for subagents.
- **Increases Resilience:** A crash in one agent does not stop the facility; other agents continue to poll and act on other tasks.
- **Scalability:** Roles can be distributed across different machines or containers as long as they have shared access to the Git repository and Registry Floor.

## 6. SUCCESS CRITERIA
- The facility can reach `AUDITED` phase with the `Governor` acting only as a simple role-launcher.
- Multiple Smith agents can operate concurrently without task collision.
- Agent traceability is maintained solely through Registry `findings` and `checkpoints`.

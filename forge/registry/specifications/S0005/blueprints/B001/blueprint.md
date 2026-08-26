# B001: HITL-Gated Choreography

> Note: The core choreography mechanism (T10-T12) has been deferred pending S0004 (Anvil) — cross-process Blackboard/lease coordination may be unnecessary if tactical roles move to in-process async execution, which would call for a different, simpler concurrency model than the one designed here. T02/T04/T06 are also deferred since they formally depend on T11. The Floor TUI (T13-T14) is deferred for prioritization reasons (low value without concurrent execution to observe), not architecture. T01, T03, and T05 remain valid and untouched — they are not specific to the cross-process execution model. This blueprint will be re-reviewed once S0004's staged rollout (B005) is at least partially proven.

## 1. OBJECTIVE
- INTENT: Satisfy S0005 by enabling parallel task execution under Director supervision.
- GOAL: Decouple agent execution from a singular Governor loop and use the Registry as a shared Blackboard.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
The coordination core consists of the `Choreographer` polling loop, an `AtomicTransaction` lease storage mechanism in Registry JSON, and the `forge floor` TUI.

### 2.2 Interface Contracts (RE-29)
- `Choreographer`: Polling loop that identifies READY tasks and attempts to acquire leases.
- `AtomicTransaction`: Exclusivity locking mechanism for AgentIDs.

### 2.3 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- Registry I/O: Trait: `RegistryWriter` | Real impl: `patch_manifest` / `AtomicTransaction` | Test double: `MockRegistryWriter`

### 2.4 Integration, Mounting & Routing Architecture (RE-81, RE-82)
- Choreographer Loop Mounting: Mount point: Orchestrator Engine (`crates/forge-cli/src/commands/work/orchestrator.rs`) | Route/Command: `forge work --choreography` | Event/Trigger: Parallel task lease acquisition & execution
- Escalation Routing: Mount point: Planner Escalation Protocol (`crates/forge-cli/src/commands/work/orchestrator/escalation.rs`) | Route/Command: Escalation event | Event/Trigger: Specification blocker triggers Analyst persona spawn
- Floor TUI Mounting: Mount point: Terminal Application Shell (`crates/forge-cli/src/commands/floor.rs`) | Route/Command: `forge floor` | Event/Trigger: State stream subscription and live TUI rendering

### 2.5 Hyrum's Law Awareness
- The lease expiry time is based on system clock; NTP drifts could theoretically affect lease duration.

### 2.6 External Dependencies (RE-35)
- `ratatui`: Used for the `forge floor` TUI.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- Collision Race: GIVEN two agents polling the floor simultaneously, WHEN they attempt to lease the same task, THEN the atomic manifest update SHALL ensure exactly one succeeds.
- Agent Crash Recovery: GIVEN a foreman that crashes while holding a lease, WHEN the expiry time is reached, THEN the `Choreographer` SHALL autonomously release the task.

### 3.2 Provable Properties (Invariants)
- P-1 (Mutex): At most one AgentID SHALL hold an active lease for any given TaskID.
- P-2 (Auto-Release): Leases MUST be released upon task completion or expiry.
- P-3 (Isolation): Parallel agents SHALL NOT access each other's worktree namespaces.

## 4. SUCCESS CRITERIA
- Parallel Throughput: Support for >= 3 concurrent Foreman instances without Registry corruption.
- Visibility: The `forge floor` TUI accurately reflects global facility state with < 1s latency.

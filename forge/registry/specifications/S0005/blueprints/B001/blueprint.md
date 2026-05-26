# B001: HITL-Gated Choreography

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

### 2.4 Hyrum's Law Awareness
- The lease expiry time is based on system clock; NTP drifts could theoretically affect lease duration.

### 2.5 External Dependencies (RE-35)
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
- Parallel Throughput: Support for ≥3 concurrent Foreman instances without Registry corruption.
- Visibility: The `forge floor` TUI accurately reflects global facility state with < 1s latency.

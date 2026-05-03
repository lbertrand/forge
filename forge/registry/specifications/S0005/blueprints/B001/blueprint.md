# B001: HITL-GATED CHOREOGRAPHY

## 1. OBJECTIVE
Enable parallel task execution under Director supervision by decoupling agent execution from a singular Governor loop and using the Registry as a shared Blackboard.

## 2. TECHNICAL DESIGN

### 2.1 Coordination Core (Phased Slices)
1. **Persistence:** `AtomicTransaction` lease storage in Registry JSON. Provides a time-bound exclusivity lock for AgentIDs.
2. **Orchestration:** `Choreographer` polling loop. Identifies READY tasks and attempts to acquire leases based on priority.
3. **Safety:** Integration test suite verifying race prevention and lease ghosting (crash recovery).
4. **Visibility:** `forge floor` TUI (ratatui) powered by a Furnace-side state aggregator.

### 2.2 Operational Mode
The facility determines the dispatch strategy via `config.orchestration_mode` (`synchronous` | `choreographic`). In choreographic mode, multiple Foreman instances can be approval-ignited in parallel.

### 2.3 Provable Properties (Invariants)
- P-1 (Mutex): At most one AgentID SHALL hold an active lease for any given TaskID.
- P-2 (Auto-Release): Leases MUST be released upon task completion or expiry.
- P-3 (Isolation): Parallel agents SHALL NOT access each other's worktree namespaces.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- **Collision Race:** GIVEN two agents polling the floor simultaneously, WHEN they attempt to lease the same task, THEN the atomic manifest update SHALL ensure exactly one succeeds.
- **Agent Crash Recovery:** GIVEN a foreman that crashes while holding a lease, WHEN the expiry time is reached, THEN the `Choreographer` SHALL autonomously release the task.

## 4. SUCCESS CRITERIA
- Parallel Throughput: Support for ≥3 concurrent Foreman instances without Registry corruption.
- Visibility: The `forge floor` TUI accurately reflects global facility state with < 1s latency.

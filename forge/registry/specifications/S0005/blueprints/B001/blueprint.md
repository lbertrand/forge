# B001: HITL-GATED CHOREOGRAPHY

## 1. OBJECTIVE
- INTENT: Implement HITL-Gated Choreography as an alternative to S0012's Synchronous Gated Mode, enabling parallel task execution under Director supervision.
- PREREQUISITE: S0012's enforcement layer (transition_task, role gates, scope gates) is assumed complete and reused.
- GOAL: Decouple agent execution from a singular Governor loop using the Registry as a shared Blackboard, while ensuring every parallel agent spawn is approved by the Director.

## 2. TECHNICAL DESIGN

### 2.1 Architecture Overview
- **MODE SELECTION:** A `config.orchestration_mode` field in `manifest.json` (`"synchronous"` | `"choreographic"`) determines the Governor's dispatch strategy.
- **BLACKBOARD SYNCHRONIZATION:** In Choreographic Mode, the Governor prompts the Director to spawn multiple Foreman instances in parallel for independent READY tasks. Each Foreman operates in its own Git Worktree.
- **ATOMIC LEASING:** A `Lease` metadata structure in the pulse state, acquired and released using `AtomicTransaction`. The lease adds a time-bound exclusivity layer on top of S0012's `transition_task` concurrency guard.
- **BATCH HITL:** PROPOSED tasks are queued for batch Director review rather than blocking the production loop. The Director reviews them via `forge review` or when the loop runs out of READY tasks.
- **OBSERVABILITY LAYER:** `forge floor` — a real-time terminal dashboard using `ratatui` to visualize the Blackboard state, active leases, and pulse streams.

### 2.2 Relationship to S0012 Enforcement
All S0012 mechanisms are reused without modification:
- `transition_task` validates state machine transitions and role constraints.
- `FORGE_AGENT_ROLE` and `FORGE_TASK_SCOPE` env vars enforce role and scope isolation per Foreman instance.
- `append_finding` and `append_audit` provide atomic durable writes.
- Computed status for blueprints/specs works identically.

The lease mechanism adds:
- Time-bound exclusivity to prevent two Foremen from claiming the same task.
- Automatic release on expiry for crash recovery.
- A coordination layer that `transition_task`'s `from_status` guard alone cannot provide (it prevents duplicate transitions but doesn't prevent duplicate *work*).

### 2.3 Interface Contracts (RE-29)
- `AgentExecutor::spawn(config, shutdown_rx) -> Result<()>`: reuses S0015 trait.
- Lease acquisition: `AtomicTransaction::execute` with `from_status` guard.

### 2.4 I/O Boundary & Trait Abstractions (RE-51, RE-52)
- Agent process spawning: Reuses `AgentExecutor` trait from S0015. No new I/O boundary introduced.
- Lease persistence: Uses `AtomicTransaction` (existing boundary). No new trait needed.

### 2.5 Provable Properties (Invariants)
- P-1 (Lease Mutex): At most one AgentID SHALL hold an active Lease for any given TaskID at a single point in time.
- P-2 (Status Immutability): Tasks in COMPLETED or DEPRECATED status SHALL NOT be available for lease.
- P-3 (Enforcement Reuse): All S0012 invariants (P-1 through P-7) hold in Choreographic Mode.
- P-4 (Worktree Isolation): Parallel Foreman instances SHALL NOT access each other's Git Worktrees.

### 2.5 Hyrum's Law Awareness
- Lease expiry timing is observable — do not depend on exact expiry values in tests; use configurable durations.

### 2.6 External Dependencies (RE-35)
- `ratatui`: new dependency for `forge floor` TUI — requires Director approval. Inclusion in this Blueprint satisfies the mandate.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- **Lease Ghosting:** GIVEN an agent that crashes after acquiring a Lease, WHEN the expiry period elapses, THEN the system SHALL autonomously release the task back to the Blackboard.
- **Race for Work:** GIVEN two Foreman instances polling simultaneously, WHEN they attempt to claim the same READY task, THEN `transition_task(from=READY, to=IN_PROGRESS)` SHALL ensure only one succeeds (the other gets STATUS_MISMATCH).
- **Batch Review:** GIVEN 3 tasks in PROPOSED status, WHEN the Director invokes `forge review`, THEN all 3 SHALL be presented for individual Y/n/s decisions.
- **Mode Switch:** GIVEN active leases in Choreographic Mode, WHEN the Director switches to Synchronous Mode, THEN the system SHALL drain active leases before switching.

## 4. SUCCESS CRITERIA
- RE-42 Compliance: 100% of agent hand-offs are persisted via the pulse state on the Blackboard.
- Enforcement Reuse: 100% of S0012 mechanisms function correctly in Choreographic Mode.
- Resilience: The facility maintains operation and recovers from individual agent crashes without data loss.
- Visibility: The `forge floor` TUI accurately reflects the global state of the facility with < 1s latency.

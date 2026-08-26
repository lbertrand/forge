# B001: Core Agent Framework & Native Anvil Engine

> Note: This blueprint's scope is now limited to T01-T04 (spawning, delegation protocol, agent-led conflict resolution, and dynamic priority management) — infrastructure independent of which reasoning engine the Anvil ultimately uses. The native Anvil Engine work itself (originally T05-T10 here, now DEPRECATED) has been decomposed into dedicated blueprints B002 (Foundation & Decision), B003 (Tool-Calling Loop), B004 (Protocol Enforcement & Safety), and B005 (Staged Rollout).

## 1. OBJECTIVE
- INTENT: Satisfy S0004 by establishing a decentralized agent swarm, evaluating/integrating a Rust-native reasoning engine ("The Anvil"), and migrating CLI launchers.
- GOAL: Implement centralized spawning, feedback/delegation protocols, and integrate a native Rust agent framework that executes a cross-language TDD pulse successfully.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
A centralized `Spawner` manages sub-agent spawning, environment injection, TTY inheritance, and specification loading. Sub-agents communicate via a Foreman-to-Smith delegation protocol and registry conflict resolution using RFC 6902 patching. The native reasoning engine ("The Anvil") integrates into `forge-core` with a Forge Protocol wrapper, unified audit logging, cognitive stagnation detection, and thin CLI subcommand launchers.

### 2.2 Interface Contracts (RE-29)
- `Spawner`: Handles loading, spawning, and environment injection for sub-agents (Foreman, Smith).
- `AnvilEngine`: Executes LLM reasoning, manages rate-limiting, and interfaces with the Forge Protocol Enforcer.

### 2.3 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- Process Spawning: Trait: `Spawner` | Real impl: `RealSpawner` | Test double: `MockSpawner`
- LLM Communication: Trait: `ReasoningClient` | Real impl: `AnvilClient` | Test double: `MockReasoningClient`

### 2.4 Integration, Mounting & Routing Architecture (RE-81, RE-82)
- Spawner Subagent Mounting: Mount point: Orchestrator Subagent Spawner (`crates/forge-cli/src/commands/work/orchestrator/spawner.rs`) | Route/Command: Subagent spawning sequence | Event/Trigger: Foreman delegation to Smith subagent
- Priority Management Tool Mounting: Mount point: Furnace Tool Registry (`crates/furnace-mcp/src/tools/priority.rs`) | Route/Command: `facility_manage_priority` tool call | Event/Trigger: Dynamic priority adjustment request

### 2.5 Hyrum's Law Awareness
- Process group IDs and TTY inheritance configurations may behave differently depending on the host OS shell environment.

### 2.6 External Dependencies (RE-35)
- Selected reasoning engine library (Rig/Goose/Zerostack): Rust library for type-safe tool calling and protocol enforcement.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- Spawning Collision: GIVEN parallel spawning attempts, WHEN multiple sub-agents inheritance contexts overlap, THEN the Spawner SHALL enforce strict workspace isolation.
- Cognitive Stagnation: GIVEN a repeating turn loop, WHEN the turn limit is reached, THEN the engine SHALL terminate with a `StagnationError`.

### 3.2 Provable Properties (Invariants)
- P-1 (Traceability): 100% of tool calls SHALL be logged with timestamps and outcomes.
- P-2 (Containment): No agent process SHALL be capable of escaping the Sandboxed Worktree boundary.

## 4. SUCCESS CRITERIA
- Swarm Delegation: Structured feedback and delegation loops pass validation.
- Native Manufacturing: Successful execution of a TDD pulse on a non-Rust project using only the native Anvil Engine.
- Performance: Turn loop processing adds < 50ms latency per step.

# S0004-B001: Core Agent Framework & Native Anvil Engine

## 1. OBJECTIVE
Establish the foundational infrastructure for a decentralized agent swarm, focusing on centralized spawning, feedback protocols, and robust conflict resolution. Evaluate, select, and fully integrate a native Rust reasoning engine ("The Anvil") to replace external CLI runners, verified by a "Language Proof" on a non-Rust project, and migrate all CLI subcommands to native agent launchers.

## 2. TECHNICAL DESIGN

### 2.1 Centralized Spawning
All sub-agents (Foreman, Smith, etc.) are spawned via a centralized `Spawner` that manages environment injection, TTY inheritance, and specification loading.

### 2.2 Feedback & Delegation
Implement the Foreman-to-Smith delegation protocol, allowing agents to provide structured feedback and request rework via the `findings.log`.

### 2.3 Conflict Resolution
Implement logic for agents to detect and resolve Registry conflicts (e.g., circular dependencies or status mismatches) autonomously using RFC 6902 patching.

### 2.4 Engine Discovery, Evaluation & Selection
Trial Rig, Goose, and Zerostack for industrial-grade tool calling and protocol enforcement.

### 2.5 The Language Proof
Verify the selected engine by executing a TDD pulse on a Python/Pytest project, proving that the native engine can reason about foreign stacks.

### 2.6 Engine Integration & Hardening
Integrate the library into `forge-core` and implement the Forge Protocol wrapper, including unified audit logging and cognitive stagnation detection.

### 2.7 Launcher Migration
Refactor `vision`, `plan`, `work`, and `review` into thin launchers that delegate to internal native agents.

## 3. Implementation Plan (Tasks)

- **T01: Centralized Spawning**: Implement the core spawner and spec loading. (COMPLETED)
- **T02: Feedback & Delegation**: Enable subagent feedback loops and Foreman oversight. (COMPLETED)
- **T03: Conflict Resolution**: Implement autonomous Registry conflict detection and resolution. (READY)
- **T04: Priority Management**: Implement the `facility_manage_priority` tool for dynamic task ordering. (READY)
- **T05: Technical Evaluation**: Trial and select the native reasoning engine. (READY)
- **T06: Language Proof PoC**: Execute a native-engine pulse on a Python project. (PENDING)
- **T07: Way Forward Memorandum**: Finalize the selection and design for full integration. (PENDING)
- **T08: Engine Integration**: Integrate the selected engine and Forge Protocol wrapper. (PENDING)
- **T09: Audit & Stagnation**: Implement unified audit logging and stagnation detection. (PENDING)
- **T10: Migrate CLI Launchers**: Refactor all primary subcommands to use native agent reasoning. (PENDING)

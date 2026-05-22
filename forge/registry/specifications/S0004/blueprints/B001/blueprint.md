# S0004-B001: Core Agent Framework

## 1. OBJECTIVE
Establish the foundational infrastructure for a decentralized agent swarm, focusing on centralized spawning, feedback protocols, and robust conflict resolution.

## 2. TECHNICAL DESIGN

### 2.1 Centralized Spawning
All sub-agents (Foreman, Smith, etc.) are spawned via a centralized `Spawner` that manages environment injection, TTY inheritance, and specification loading.

### 2.2 Feedback & Delegation
Implement the Foreman-to-Smith delegation protocol, allowing agents to provide structured feedback and request rework via the `findings.log`.

### 2.3 Conflict Resolution
Implement logic for agents to detect and resolve Registry conflicts (e.g., circular dependencies or status mismatches) autonomously using RFC 6902 patching.

## 3. Implementation Plan (Tasks)

- **T01: Centralized Spawning**: Implement the core spawner and spec loading. (COMPLETED)
- **T02: Feedback & Delegation**: Enable subagent feedback loops and Foreman oversight. (COMPLETED)
- **T03: Conflict Resolution**: Implement autonomous Registry conflict detection and resolution. (READY)
- **T04: Priority Management**: Implement the `facility_manage_priority` tool for dynamic task ordering. (READY)

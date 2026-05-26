# B001: Secure Sandboxing & macOS Isolation

## 1. OBJECTIVE
- INTENT: Satisfy S0008 by implementing kernel-level isolation for agent processes on macOS.
- GOAL: Wrap agent processes in Seatbelt profiles and Unix process groups to ensure strict resource boundaries.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
The sandboxing core consists of `SandboxedExecutor` wrapping the agent process with Unix process groups (`setpgid`) and dynamic Scheme-based sandbox profiles (`.sb`).

### 2.2 Interface Contracts (RE-29)
- `SandboxedExecutor`: Implements `AgentExecutor` to spawn sandboxed agent processes.

### 2.3 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- OS Process Spawning: Trait: `AgentExecutor` | Real impl: `SandboxedExecutor` | Test double: `MockExecutor`

### 2.4 Hyrum's Law Awareness
- System environment libraries required by specific language runtimes must be dynamically discovered and whitelisted.

### 2.5 External Dependencies (RE-35)
- macOS Seatbelt (`sandbox-exec`): Host utility for sandboxing.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- Unauthorized Write: GIVEN a `SandboxedExecutor`, WHEN the agent attempts to write to a path outside its workspace, THEN the macOS kernel SHALL block the operation.
- Network Leak: GIVEN a sandboxed agent, WHEN it attempts to reach an unwhitelisted domain, THEN the connection SHALL be refused.

### 3.2 Provable Properties (Invariants)
- P-1 (Strict Containment): No agent process shall be capable of writing to any path not explicitly whitelisted in its sandbox profile.
- P-2 (Network Purity): No unauthorized network packets shall leave the agent process boundary.
- P-3 (Clean Exit): Every agent pulse MUST result in zero surviving subprocesses.

## 4. SUCCESS CRITERIA
- Statically generated Scheme profiles execute cleanly.
- Process group signals propagate recursively, leaving zero zombie processes.

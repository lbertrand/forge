# S0008-B001: Secure Sandboxing & macOS Isolation

## 1. OBJECTIVE
Implement kernel-level isolation for agent processes on macOS using Seatbelt (`sandbox-exec`) and Unix process groups.

## 2. TECHNICAL DESIGN

### 2.1 The Sandboxed Executor
Implement a `SandboxedExecutor` that wraps agent processes. It will dynamically generate a least-privilege `.sb` profile for each pulse.

### 2.2 Process Group Termination
Ensure all descendant processes are terminated recursively by placing the agent in a new process group (`setpgid`) and signaling the entire group on termination.

## 3. Implementation Plan (Tasks)

- **T01: Feasibility Study**: Evaluate Zerobox/Birdcage vs. raw Seatbelt for agent isolation. (READY)
- **T02: Process Group Termination**: Implement `setpgid` and recursive kill logic. (PENDING)
- **T03: Dynamic Profile Generator**: Implement scheme-based sandbox profile generation. (PENDING)
- **T04: SandboxedExecutor**: Implement the `AgentExecutor` trait with sandbox enforcement. (PENDING)
- **T05: Security Integration Tests**: Verify isolation via unauthorized write and network leak tests. (PENDING)

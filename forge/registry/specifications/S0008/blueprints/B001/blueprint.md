# B001: MACOS SECURE SANDBOXING IMPLEMENTATION

## 1. OBJECTIVE
- INTENT: Implement the security requirements defined in S0008 using macOS-native isolation.
- GOAL: Establish a zero-overhead execution environment that protects the host system from unauthorized agent activity.

## 2. TECHNICAL DESIGN (RE-9)

### 2.1 Architecture Overview
- **SANDBOX GENERATOR:** A Rust module in `forge-core` that dynamically generates Scheme-based `.sb` profiles tailored to the specific task workspace.
- **PROCESS ISOLATION:** Integration of `sandbox-exec` into the `spawn_agent` loop, wrapping the Gemini/Anvil process within the kernel Seatbelt.
- **WHIETLISTING LOGIC:** Automated path resolution to allow read/write access only to the assigned `forge/.runtime/workspaces/<global_id>/` and read-only access to system binaries.
- **GROUP SIGNALING:** Utilization of Unix Process Groups (`setpgid`) to track all descendant processes and ensure 100% cleanup via group-targeted `SIGKILL`.

### 2.2 Interface Contracts (RE-26)
- `SandboxExecutor::spawn(profile_path, workspace_path, cmd) -> Result<Child>`: wraps `sandbox-exec`.
- `ProcessGroup::kill_all(pgid) -> Result<()>`: wraps `kill(-pgid, SIGKILL)`.

### 2.3 I/O Boundary & Trait Abstractions (RE-51, RE-52)
- `sandbox-exec` process spawning: Trait: `SandboxExecutor` | Real impl: `sandbox_exec.rs` | Test double: `MockSandboxExecutor`
- Unix process group signaling (`setpgid`, `kill`): Trait: `ProcessGroup` | Real impl: `process_group.rs` | Test double: `MockProcessGroup`

### 2.4 Provable Properties (Invariants)
- P-1 (Path Containment): No sandboxed process SHALL have write access to any directory outside the task workspace root.
- P-2 (Network Denial): No unauthorized network packets SHALL egress the sandbox boundary (except for whitelisted API endpoints).
- P-3 (Zero Orphanage): The system SHALL ensure zero surviving subprocesses in the process group after the primary agent pulse exits.

### 2.5 Hyrum's Law Awareness
- Sandbox profile path format is observable — callers must not hardcode `.sb` path structure.

### 2.6 External Dependencies (RE-32)
- macOS `sandbox-exec`: system binary, no Cargo dependency needed.

## 3. BDD SCENARIOS (RE-18)

### 3.1 Edge Case Catalog
- **Unauthorized System Write:** GIVEN a sandboxed agent pulse, WHEN the agent attempts to modify `/etc/ssh/sshd_config`, THEN the macOS kernel SHALL block the syscall.
- **Outbound Socket Leak:** GIVEN a sandboxed agent, WHEN it attempts to connect to a non-whitelisted IP address, THEN the connection SHALL be refused.
- **Background Fork:** GIVEN an agent that spawns multiple background processes, WHEN the pulse finishes, THEN all PIDs in the process group SHALL be immediately reaped.

## 4. SUCCESS CRITERIA
- RE-31 Compliance: Zero exposure of secrets or unauthorized host paths to agent pulses.
- Verified Containment: Automated security tests confirm that unauthorized file and network access attempts are correctly intercepted.
- Efficiency: Sandbox setup and cleanup adds < 100ms to the total pulse duration.

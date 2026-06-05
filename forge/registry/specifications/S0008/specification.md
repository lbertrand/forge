# S0008: Secure Sandboxing & macOS Isolation

## 1. STATEMENT OF INTENT
- INTENT: Define security requirements for macOS kernel-level sandboxing and process isolation to protect the host system.
- SCOPE: Implementation of macOS Seatbelt (sandbox-exec) isolation for all agent pulses and recursive process management.
- GOAL: Transition from hardcoded spawning to a testable `SandboxedExecutor` that wraps agent processes within the macOS kernel Seatbelt.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Sandboxed Executor
- Ubiquitous: The system SHALL implement a `SandboxedExecutor` struct in `forge-cli/src/commands/work/worker/executor.rs`.
- Ubiquitous: The `SandboxedExecutor` SHALL implement the `AgentExecutor` trait (defined in S0015).
- Ubiquitous: The `SandboxedExecutor` SHALL generate a dynamic, least-privilege sandbox profile (`.sb`) before spawning.

### 2.2 Security Isolation
- Ubiquitous: The system SHALL enforce mandatory file system whitelisting, permitting read/write access only to the assigned Task Workspace and read-only access to essential system runtimes.
- Ubiquitous: The `SandboxedExecutor` SHALL dynamically adjust file system whitelists to include the binary paths and essential system libraries required by the project's technology stack (e.g., Python, Node.js, Go) as defined in `manifest.config.stack`.
- Ubiquitous: The system SHALL enforce network isolation by blocking all outbound traffic except for permitted API endpoints (via `(allow network-outbound ...)`).
- Ubiquitous: The system SHALL block all unauthorized system calls, including inter-process communication (IPC) outside the sandbox boundary.

### 2.3 Process & Resource Management
- Ubiquitous: The system SHALL use Unix process groups (`setpgid`) to ensure recursive termination of all child processes spawned during a pulse.
- Ubiquitous: Every `SandboxedExecutor::spawn` call SHALL ensure the child is placed in a new process group.
- Ubiquitous: The system SHALL empirically verify sandbox enforcement (via a "canary" write attempt to a non-whitelisted path) before each implementation pulse.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Unauthorized Write: GIVEN a `SandboxedExecutor`, WHEN the agent attempts to write to a path outside its workspace, THEN the macOS kernel SHALL block the operation.
- Stack Whitelisting: GIVEN a project with a specific technology stack (e.g., Python), WHEN the `SandboxedExecutor` initializes, THEN the sandbox profile MUST include read-only access to the relevant interpreter and its standard libraries.
- Network Leak: GIVEN a sandboxed agent, WHEN it attempts to reach an unwhitelisted domain, THEN the connection SHALL be refused.
- Recursive Kill: GIVEN a sandboxed process group, WHEN the pulse is terminated, THEN the system SHALL ensure all child processes are killed via the process group.

### 3.2 Provable Properties (Invariants)
- P-1 (Strict Containment): No agent process shall be capable of writing to any path not explicitly whitelisted in its sandbox profile.
- P-2 (Network Purity): No unauthorized network packets shall leave the agent process boundary.
- P-3 (Clean Exit): Every agent pulse MUST result in zero surviving subprocesses.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Support for Linux (Namespaces/cgroups) or Windows (AppContainer) in this specification.
- Non-Goal: Hardware-level virtualization (e.g., Firecracker, MicroVMs).

### 4.2 Technical Constraints (RE-35)
- **Isolation Engine:** macOS Seatbelt (`sandbox-exec`).
- **Profile Format:** Scheme-based `.sb` profiles.
- **Process Management:** POSIX Process Groups (`setpgid`, `kill -PGID`).
- **Language:** Rust (Syscall wrappers).

### 4.3 Architectural Rationale
- Selected Approach: Raw macOS Seatbelt sandboxing utilizing dynamic Scheme-based (`.sb`) profiles.
- Alternatives Considered: 
  - **Docker/Virtualization**: Rejected due to heavy host environment dependencies and startup latency.
  - **Zerobox**: Evaluated as a potential high-level wrapper. While it offers domain-level filtering and credential injection via an embedded MITM proxy, it was rejected due to its heavy runtime dependency footprint, potential performance overhead (~20-50ms), and added complexity.
  - **Birdcage**: Evaluated as a library-level sandboxing wrapper. Rejected because it restricts configuration expressiveness and obscures direct Scheme manipulation, which is required to dynamically whitelist interpreter stacks.
- Technical Recommendation Rationale: Raw macOS Seatbelt (either via `sandbox-exec` or direct FFI calls to `sandbox_init` in `libsystem_sandbox.dylib`) offers microscopic performance overhead (<2ms), zero third-party dependencies, and absolute flexibility in specifying least-privilege whitelists for technology-stack interpreters and POSIX process groups.
- Expected Consequences: macOS-only compatibility for the `SandboxedExecutor` implementation.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- macOS Enforcement: Successful integration of `SandboxedExecutor` into the agent spawning logic.
- Isolation Verification: Empirical tests confirm that unauthorized file and network access attempts are blocked.
- Process Hygiene: Automated verification that zero zombie or orphaned processes remain after pulse completion.
- Performance: Sandbox profile generation and launch overhead adds < 100ms to pulse initialization.

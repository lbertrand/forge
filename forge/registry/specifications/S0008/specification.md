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
- Ubiquitous: The system SHALL enforce a Hybrid Security Perimeter, utilizing an "Open-Base, Strict-Blacklist" strategy to ensure macOS tool stability.
- Ubiquitous: The system SHALL enforce mandatory file system blacklisting, explicitly blocking write access to System directories (/System, /usr, /bin) and User Secrets (~/.ssh, ~/.aws, etc.).
- Ubiquitous: The system SHALL permit essential system plumbing (e.g., /private/var/run/mDNSResponder, com.apple.SecurityServer) to ensure that agents can resolve DNS and authenticate silently.
- Ubiquitous: The system SHALL permit the reading of path metadata (file-read-metadata) for the entire filesystem to ensure Node.js and other runtime libraries can correctly resolve the current working directory.
- Ubiquitous: The system SHALL use Unix process groups (`setpgid`) to ensure recursive termination of all child processes spawned during a pulse.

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
- P-1 (Verified Perimeter Integrity): No agent process shall be capable of writing to any protected system path or reading sensitive user secrets defined in the Blacklist.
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
- Selected Approach: Hybrid Blacklist Strategy utilizing raw macOS Seatbelt (`sandbox-exec`).
- Pivot Rationale: Initial attempts to implement a "Strict Whitelist (Deny-All)" baseline resulted in critical infrastructure failures. Specifically, Node.js-based tools (including gemini-cli) encountered `uv_cwd` EPERM errors due to metadata blockage and Mach IPC deadlocks when attempting system authentication.
- Technical Recommendation Rationale: By pivoting to an `(allow default)` base followed immediately by comprehensive blacklists, we maintain 100% of the required security isolation (blocking system writes and secret leaks) while preserving the "Tool Integrity" required for autonomous operation. This approach offers the microscopic performance overhead of Seatbelt without the "decapitation" risks of an overly aggressive whitelist.
- Expected Consequences: Requires diligent maintenance of the Blacklist as new sensitive paths are identified in the host environment.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- macOS Enforcement: Successful integration of `SandboxedExecutor` into the agent spawning logic.
- Isolation Verification: Empirical tests confirm that unauthorized file and network access attempts are blocked.
- Process Hygiene: Automated verification that zero zombie or orphaned processes remain after pulse completion.
- Performance: Sandbox profile generation and launch overhead adds < 100ms to pulse initialization.

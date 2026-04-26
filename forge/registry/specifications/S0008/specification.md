# S0008: SECURE SANDBOXING & MACOS ISOLATION

## 1. STATEMENT OF INTENT
- INTENT: Define security requirements for macOS kernel-level sandboxing and process isolation to protect the host system.
- SCOPE: Implementation of macOS Seatbelt (sandbox-exec) isolation for all agent pulses and recursive process management.
- GOAL: Protect the host system from unauthorized agent actions and ensure 100% clean process termination.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 macOS Sandbox Provider
- Ubiquitous: The system SHALL provide a specialized Sandbox Provider for macOS using the Seatbelt (sandbox-exec) facility.
- Ubiquitous: The system SHALL generate dynamic, least-privilege sandbox profiles (`.sb` files) for every agent pulse.

### 2.2 Security Isolation
- Ubiquitous: The system SHALL enforce mandatory file system whitelisting, permitting read/write access only to the assigned Task Workspace and read-only access to essential system runtimes.
- Ubiquitous: The system SHALL enforce network isolation by blocking all outbound traffic except for permitted API endpoints.
- Ubiquitous: The system SHALL block all unauthorized system calls, including inter-process communication (IPC) outside the sandbox boundary.

### 2.3 Process & Resource Management
- Ubiquitous: The system SHALL use Unix process groups to ensure recursive termination of all child processes spawned during a pulse.
- Optional: The system SHALL support basic CPU and memory limits to prevent agent-driven resource exhaustion.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Unauthorized Write: GIVEN an agent pulse, WHEN the agent attempts to write to a path outside its workspace, THEN the macOS kernel SHALL block the operation.
- Network Leak: GIVEN a sandboxed agent, WHEN it attempts to reach an unwhitelisted domain, THEN the connection SHALL be refused.
- Recursive Kill: GIVEN an agent that spawns background processes, WHEN the pulse is terminated, THEN the system SHALL ensure all child processes are killed via the process group.

### 3.2 Provable Properties (Invariants)
- P-1 (Strict Containment): No agent process shall be capable of writing to any path not explicitly whitelisted in its sandbox profile.
- P-2 (Network Purity): No unauthorized network packets shall leave the agent process boundary.
- P-3 (Clean Exit): Every agent pulse MUST result in zero surviving subprocesses.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Support for Linux (Namespaces/cgroups) or Windows (AppContainer) in this specification.
- Non-Goal: Hardware-level virtualization (e.g., Firecracker, MicroVMs).
- Non-Goal: Real-time malware scanning of files written within the workspace.

### 4.2 Technical Deviations (Technology Stack)
- **Isolation Engine:** macOS Seatbelt (`sandbox-exec`).
- **Profile Format:** Scheme-based `.sb` profiles.
- **Process Management:** POSIX Process Groups (`setpgid`, `kill -PGID`).
- **Language:** Rust (Syscall wrappers).
### 4.3 Alternative Exploration (Architectural Rationale) (RE-24)
- **Path A: Docker/Containerization:**
    - *Discarded:* Significant overhead for short-lived agent pulses; requires Docker Desktop on macOS.
- **Path B: Handrolled macOS Seatbelt (Original Plan):**
    - *Rationale:* Native kernel-level enforcement with near-zero overhead; allows precise control via Scheme-based profiles and `sandbox-exec`.
- **Path C: Zerobox (OpenAI Codex Engine):**
    - *Potential:* Mature Rust implementation of Seatbelt and Linux isolation. Handles complex filtering and secret injection natively in Rust.
- **Path D: Birdcage (Phylum):**
    - *Potential:* Cross-platform (macOS, Linux, Windows) Rust sandboxing designed specifically for protecting CLI tools from malicious code.
- **Path E: Wasmtime / Software Sandboxing:**
    - *Potential:* Future evolution toward architecture-independent isolation by running agents in a WebAssembly VM.

## 5. SUCCESS CRITERIA
- macOS Enforcement: Successful integration of `sandbox-exec` into the agent spawning logic.
- Isolation Verification: Empirical tests confirm that unauthorized file and network access attempts are blocked.
- Process Hygiene: Automated verification that zero zombie or orphaned processes remain after pulse completion.
- Performance: Sandbox profile generation and launch overhead adds < 100ms to pulse initialization.

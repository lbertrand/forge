# S0009: SECURE SANDBOXING & PLATFORM ABSTRACTION
Status: DRAFT

## 1. STATEMENT OF INTENT
This specification formally defines the requirements for OS-level sandboxing and cross-platform abstraction within the Forge manufacturing facility. Forge must move away from scattered platform-specific code in its "Effectful Shell" and instead utilize a unified **Platform Provider API**. This ensures that core logic remains portable while allowing for industrial-grade, OS-enforced security boundaries (e.g., macOS Seatbelt) and reliable process management across all supported platforms.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 Platform Provider API
- Ubiquitous: The system shall provide a unified `PlatformProvider` interface to abstract all OS-specific operations, including process spawning, termination, and file permissions.
- Ubiquitous: The system shall implement specialized providers for each supported operating system (e.g., `MacOsProvider`, `LinuxProvider`, `WindowsProvider`) and select the appropriate provider at runtime based on the host environment.

### 2.2 Secure Sandboxing & Isolation
- Ubiquitous: The `PlatformProvider` shall enforce workspace isolation using kernel-level sandboxing (e.g., macOS `sandbox-exec`).
- Ubiquitous: The system shall generate dynamic, least-privilege sandbox profiles (e.g., `.sb` files) for every agent pulse, denying all file system and network access by default.
- Ubiquitous: The system shall whitelist only the specific workspace, registry paths, and required system runtimes necessary for the pulse's execution within the sandbox profile.

### 2.3 Process Management
- Ubiquitous: The `PlatformProvider` shall manage the full lifecycle of agent subprocesses, including process group assignment and recursive termination.
- Ubiquitous: The system shall ensure that killing an agent process also terminates all of its child processes, preventing "zombie" or "leaked" background tasks regardless of the platform.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- **Unauthorized Access:** GIVEN a task running in a sandbox WHEN it attempts to read sensitive files outside its whitelists (e.g., `~/.ssh/id_rsa`) THEN the operation must be blocked at the kernel level by the host OS.
- **Zombie Prevention:** GIVEN a macOS or Linux host WHEN an agent is spawned THEN the system must use process group IDs (PGID) to ensure recursive termination of the entire process tree upon completion or failure.
- **Job Objects (Windows):** GIVEN a Windows host WHEN an agent is spawned THEN the system must utilize Job Objects to ensure complete process tree termination.

### 3.2 Provable Properties (Invariants)
- **P-1 (Containment):** No agent process shall be capable of modifying or reading files outside its explicitly whitelisted sandbox boundaries.
- **P-2 (Termination Finality):** No agent process shall leave orphaned child processes running after the primary pulse concludes, is timed out, or is manually terminated.
- **P-3 (Platform Agnosticism):** High-level orchestration code (The Governor) shall contain zero platform-specific `#[cfg]` blocks for process or file operations.

## 4. SUCCESS CRITERIA
- Implementation of the `PlatformProvider` trait and providers for macOS and Linux.
- Refactoring of core orchestration code (Governor) to use the `PlatformProvider` API exclusively, removing all inline `#[cfg]` blocks.
- Empirical verification of kernel-level blocking for unauthorized file system access during simulated agent pulses.
- Zero "zombie" processes detected after simulated agent crashes or timeouts across all supported platforms.

# S0009: SECURE SANDBOXING & PLATFORM ABSTRACTION
Status: PROPOSED

## 1. STATEMENT OF INTENT
This specification formally defines the requirements for OS-level sandboxing and cross-platform abstraction within the Forge manufacturing facility. Forge must move away from scattered platform-specific code (`#[cfg]` blocks) in its "Effectful Shell" and instead utilize a unified **Platform Provider API**. This ensures that core logic remains portable while allowing for industrial-grade, OS-enforced security boundaries (e.g., macOS Seatbelt).

## 2. PROBLEM STATEMENT
Currently, Forge uses "soft" isolation and relies on scattered `#[cfg(unix)]` blocks for process management and file permissions. This leads to:
1.  **Security Gaps**: Agents can navigate outside their workspaces because isolation is only enforced at the application level.
2.  **Architectural Debt**: Platform-specific logic is threaded through high-level orchestration code, making it difficult to support new operating systems (e.g., Windows) or security models.

## 3. FUNCTIONAL REQUIREMENTS (EARS)

### 3.1 Platform Provider API
* Ubiquitous: The system shall provide a unified `PlatformProvider` interface to abstract all OS-specific operations.
* Ubiquitous: The system shall implement specialized providers for each supported operating system (e.g., `MacOsProvider`, `LinuxProvider`, `WindowsProvider`).
* Ubiquitous: The system shall select the appropriate `PlatformProvider` at runtime based on the host environment.

### 3.2 Secure Sandboxing (Isolation)
* Ubiquitous: The `PlatformProvider` shall enforce workspace isolation using kernel-level sandboxing (e.g., macOS `sandbox-exec`).
* Ubiquitous: The system shall generate dynamic, least-privilege sandbox profiles (e.g., `.sb` files) for every agent pulse.
* Ubiquitous: The sandbox profile shall explicitly DENY ALL file system and network access by default, only whitelisting the workspace, registry, and required system runtimes.

### 3.3 Process Management
* Ubiquitous: The `PlatformProvider` shall manage the full lifecycle of agent subprocesses, including process group assignment and recursive termination.
* Ubiquitous: The system shall ensure that killing an agent process also terminates all of its child processes, preventing "zombie" or "leaked" background tasks.

### 3.4 Filesystem Extensions
* Ubiquitous: The `PlatformProvider` shall abstract platform-specific file attributes and permission sets (e.g., Unix `chmod`).

## 4. EDGE CASE CATALOG

* **GIVEN** a macOS host **WHEN** an agent is spawned **THEN** the system uses `sandbox-exec` and `kill -PGID` via the `MacOsProvider`.
* **GIVEN** a Windows host **WHEN** an agent is spawned **THEN** the system uses Job Objects via the `WindowsProvider` to ensure process tree termination.
* **GIVEN** a task running in a sandbox **WHEN** it attempts to read `~/.ssh/id_rsa` **THEN** the operation is blocked at the kernel level.

## 5. PROVABLE PROPERTIES (INVARIANTS)
* **P-1 (Containment):** No agent process can modify or read files outside its whitelisted sandbox boundaries.
* **P-2 (Termination):** No agent process can leave orphaned child processes running after the primary pulse concludes.
* **P-3 (Agnosticism):** High-level orchestration code (The Governor) contains ZERO platform-specific `#[cfg]` blocks for process or file operations.

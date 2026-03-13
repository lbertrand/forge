# B0009: SECURE SANDBOXING & PLATFORM ABSTRACTION
Status: DRAFT

## 1. OBJECTIVE
This Blueprint implements the requirements defined in S0009 (Secure Sandboxing & Platform Abstraction) to ensure that agent processes are contained and platform-agnostic.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
The system implements a unified `PlatformProvider` interface for OS-level sandboxing and cross-platform abstraction.
- **PlatformProvider Interface**: Core abstraction for all OS-specific operations (spawning, termination, file permissions).
- **macOS Implementation**: Uses `sandbox-exec` for isolation and Unix process groups (`pgid`) for recursive tree termination.

#### Interface Methods
- `fn wrap_command(&self, cmd: &mut Command, policy: &SandboxPolicy) -> Result<()>;`
- `fn kill_process_tree(&self, pid: u32) -> Result<()>;`
- `fn set_process_group(&self, cmd: &mut Command) -> Result<()>;`

### 2.2 Provable Properties (Invariants)
- **P-1 (Process Containment)**: The system shall ensure no child process spawned by an agent outlives the primary agent pulse.
- **P-2 (Path Restriction)**: The platform provider shall block any write access attempt outside the authorized workspace path for the current task.

### 2.3 External Dependencies
- `sandbox-exec`: macOS kernel-level sandboxing.

## 3. BDD SCENARIOS (RE-31)
- **GIVEN** a task is running **WHEN** the agent attempts to write outside its authorized worktree **THEN** the OS kernel shall block the operation via the sandbox policy.
- **GIVEN** an agent pulse is killed **WHEN** the pulse had spawned child processes **THEN** the platform provider shall ensure all children are recursively terminated.
- **GIVEN** an orchestration command (e.g., spawn_agent) **WHEN** running on different operating systems **THEN** the code shall use the injected `PlatformProvider` without conditional compilation blocks.

## 4. SUCCESS CRITERIA
- Successful sandboxing of agent operations, verified by tests attempting out-of-bounds access.
- Zero orphaned child processes after agent termination, verified by system process tree checks.
- Successful builds and tests on macOS using the `MacOsProvider` abstraction.
- Removal of `#[cfg(unix)]` blocks from Governor orchestration logic.

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0009-T01 | Define Platform Provider API | READY |
| B0009-T02 | Implement MacOsProvider with Seatbelt Isolation | PENDING |
| B0009-T03 | Refactor Governor to use Platform Provider API | PENDING |
| B0009-T04 | Add Registry Configuration for Sandboxing | PENDING |

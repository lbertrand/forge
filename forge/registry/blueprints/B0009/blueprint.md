# B0009: SECURE SANDBOXING & PLATFORM ABSTRACTION
Status: DRAFT
## 1. SPECIFICATION REFERENCE
This Blueprint implements the requirements defined in S0009 (Secure Sandboxing & Platform Abstraction).

## 2. EDGE CASE CATALOG & BDD SCENARIOS
* **GIVEN** a task is running **WHEN** the agent attempts to write outside the worktree **THEN** the OS kernel shall block the operation.
* **GIVEN** an agent pulse is killed **WHEN** the pulse had spawned child processes **THEN** the platform provider shall ensure all children are recursively terminated.

## 3. PROVABLE PROPERTIES (INVARIANTS)
* **P-1 (Containment):** No agent process can escape its sandbox.
* **P-2 (Termination):** No agent pulse can leave orphaned child processes.
* **P-3 (Agnosticism):** High-level orchestration code contains zero `#[cfg]` blocks for OS-specific tasks.

## 4. TECHNICAL DESIGN

### 4.1 `PlatformProvider` Trait (The API)
- **Location**: `crates/forge-core/src/system/mod.rs`
- Defines the core abstraction for all OS-specific operations.
- `fn wrap_command(&self, cmd: &mut Command, policy: &SandboxPolicy) -> Result<()>;`
- `fn kill_process_tree(&self, pid: u32) -> Result<()>;`
- `fn set_process_group(&self, cmd: &mut Command) -> Result<()>;`

### 4.2 `MacOsProvider` (First Implementation)
- **Location**: `crates/forge-core/src/system/macos.rs`
- Implements `PlatformProvider` specifically for macOS.
- Uses `sandbox-exec` for isolation.
- Uses Unix process groups (`pgid`) for tree termination.

### 4.3 Governor Refactoring
- Replace existing `#[cfg(unix)]` blocks in `crates/forge-cli/src/commands/work.rs` with calls to the `PlatformProvider`.
- Inject the appropriate provider into the Governor during initialization.

### 4.4 Task Decomposition
1.  `B0009-T01`: Define the `PlatformProvider` API and `SandboxPolicy`.
2.  `B0009-T02`: Implement the `MacOsProvider`.
3.  `B0009-T03`: Refactor `spawn_agent` and `ChildGuard` to use the `PlatformProvider`.
4.  `B0009-T04`: Configure the provider in the registry manifest.

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0009-T01 | Define Platform Provider API | PENDING |
| B0009-T02 | Implement MacOsProvider with Seatbelt Isolation | PENDING |
| B0009-T03 | Refactor Governor to use Platform Provider API | PENDING |
| B0009-T04 | Add Registry Configuration for Sandboxing | PENDING |

# B0009: MACOS SECURE SANDBOXING IMPLEMENTATION
Status: IMPLEMENTATION

## 1. OBJECTIVE
- INTENT: Implement the security requirements defined in S0009 using macOS-native isolation.
- SCOPE: `sandbox-exec` profile generation and Unix process group management.
- GOAL: Establish a secure, isolated execution environment for all agent pulses on macOS.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
- SANDBOX WRAPPER: A Rust module to generate and apply Seatbelt (`.sb`) profiles.
- DYNAMIC PROFILES: Templates that whitelist specific Registry and Workspace paths at runtime.
- NETWORK BLOCKER: Sandbox rules to deny `network-outbound` except for explicitly defined API hosts.
- PROCESS ORCHESTRATOR: Updated `spawn_agent` logic to use `setpgid` and recursive `kill` signals.

### 2.2 Profile Template (Scheme)
```scheme
(version 1)
(deny default)
(allow file-read* (subpath "/"))
(allow file-write* (subpath "/path/to/workspace"))
(allow file-write* (subpath "/path/to/registry"))
(deny network-outbound)
(allow network-outbound (remote tcp "*:443")) ; Controlled later
```

### 2.3 External Dependencies
- `sandbox-exec`: macOS system utility for applying sandbox profiles.

## 3. BDD SCENARIOS (RE-31)
- Write Protection: GIVEN a sandboxed agent, WHEN it attempts to write to `/etc/hosts`, THEN macOS SHALL deny the request.
- Pulse Cleanup: GIVEN an agent that spawns a background thread or process, WHEN the pulse finishes, THEN the system SHALL ensure all related PIDs are terminated.

## 4. SUCCESS CRITERIA
- macOS Enforcement: All agent pulses run under `sandbox-exec`.
- Verified Containment: Automated tests prove file and network restrictions are active.

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0009-T01 | Implement macOS Sandbox Profile Generator | READY |
| B0009-T02 | Integrate sandbox-exec into Agent Spawner | PENDING |
| B0009-T03 | Implement Recursive Process Group Termination | PENDING |
| B0009-T04 | Verify Isolation via Security Integration Tests | PENDING |

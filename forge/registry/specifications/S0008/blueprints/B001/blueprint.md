# B001: MACOS SECURE SANDBOXING (GATED EXECUTOR)

## 1. OBJECTIVE
Implement the security requirements defined in S0008 by providing a `SandboxedExecutor` that implements the `AgentExecutor` trait, ensuring kernel-level isolation for every agent pulse.

## 2. TECHNICAL DESIGN

### 2.1 The Sandboxed Executor (Decorator Pattern)
Sandboxing is implemented as a specialized implementation of the `AgentExecutor` trait (S0015):
- `struct SandboxedExecutor`: Wraps a base execution call and decorates it with macOS Seatbelt constraints.
- **DYNAMISM:** Generates an ephemeral `.sb` profile for each pulse, whitelisting only the specific `forge/.runtime/workspaces/<global_id>` for write access.

### 2.2 Security Enforcement Layers
- **FILE SYSTEM:** Strict whitelisting. Read-only for system binaries and Forge root; Read/Write only for the assigned task workspace.
- **NETWORK:** Default deny for all outbound traffic. Opt-in whitelisting for LLM provider API endpoints.
- **PROCESS HYGIENE:** Use of Unix Process Groups (`setpgid`). The executor ensures the child process is a session leader, allowing the orchestrator to perform recursive `SIGKILL` on the entire group.

### 2.3 Interface Contracts (RE-29)
- `SandboxProfileGenerator::generate(config: PulseConfig) -> Result<String>`: Scheme profile generation.
- `AgentExecutor::spawn(...)`: The `SandboxedExecutor` implementation of the S0015 trait.

### 2.4 Provable Properties (Invariants)
- P-1 (Containment): No sandboxed agent SHALL have write access outside its workspace root.
- P-2 (Zero Leakage): No unauthorized network packets SHALL leave the agent process boundary.
- P-3 (Recursive Reap): All descendant processes MUST be terminated upon pulse exit.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- **Unauthorized Path Attack:** GIVEN a `SandboxedExecutor`, WHEN the agent pulse attempts to write to `/tmp/poison`, THEN the macOS kernel SHALL return a permission error.
- **Leaky Child Process:** GIVEN an agent that spawns a background `tail` process, WHEN the pulse finishes, THEN the background process SHALL be reaped within 100ms via PGID signaling.

## 4. SUCCESS CRITERIA
- RE-34 Compliance: Zero exposure of secrets or unauthorized host paths.
- Performance: Sandbox profile generation and launch adds < 100ms overhead.
- Verified Isolation: Empirical security tests confirm 100% kernel-level enforcement.

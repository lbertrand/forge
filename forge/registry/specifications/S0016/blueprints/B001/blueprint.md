# B001: INTERACTIVE SHELL BRIDGE

## 1. OBJECTIVE
Establish a functional bridge for the strategic phases of the Forge by enabling an interactive chat mode between the Director and the agent sub-processes.

## 2. TECHNICAL DESIGN

### 2.1 Extended Spawn Configuration
The `SpawnConfig` struct (defined in `spawner.rs`) will be extended with an `is_interactive` field:
- `pub is_interactive: bool`: Toggles between continuous log-captured execution and interactive terminal inheritance.

### 2.2 I/O Inheritance (The Bridge)
When `is_interactive` is true, the `tokio::process::Command` will be configured as follows:
- `stdin(Stdio::inherit())`
- `stdout(Stdio::inherit())`
- `stderr(Stdio::inherit())`
- **FLAG OMISSION:** The `-y` (yes/auto-approve) flag will be excluded from the CLI arguments to ensure the `gemini` CLI enters its native chat loop.

### 2.3 Strategic Phase Launchers
- **FORGE VISION:** Loads `forge/assets/agents/analyst.md` as the persona. Spawns an interactive session in the project root.
- **FORGE PLAN:** Loads `forge/assets/agents/planner.md` as the persona. Spawns an interactive session for a specific specification context.

### 2.4 Interface Contracts (RE-29)
- `spawn_agent(config: SpawnConfig) -> Result<()>`: updated to handle the branch between interactive and non-interactive.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- **TTY Hand-off:** GIVEN `is_interactive: true`, WHEN the process is spawned, THEN the terminal focus SHALL shift to the child agent.
- **Completion Trace:** GIVEN an interactive session, WHEN the agent exits (status 0), THEN the final audit trail SHALL note the manual completion of the strategic phase.

## 4. SUCCESS CRITERIA
- RE-36 Compliance: Strategic phases are now functional and provide the ultimate HITL (Human-In-The-Loop) gate.
- Simplicity: Zero new dependencies added to the `forge-cli` for this bridge.

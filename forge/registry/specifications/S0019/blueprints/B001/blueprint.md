# B001: Industrial Merge Service & Integrator Persona

## 1. OBJECTIVE
- INTENT: Satisfy S0019 by defining the core logic and interface contracts for the centralized merge service and the Integrator agent.
- GOAL: Standardize industrial finalization (Merging, Archiving, Syncing) into a single, atomic code path.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Service Architecture
- Location: `crates/forge-core/src/industrial/merge/`
- Responsibility: Orchestrate the transition from `APPROVED` to `COMPLETED`.

### 2.2 Task Decomposition
- **T01 (COMPLETED):** Define AgentRole::Integrator.
- **T02:** Harden Integrator Persona for Surgical Efficiency.
- **T03:** Extract `IndustrialMergeService` to `forge-core` and refactor `forge merge` CLI.
- **T04:** Implement `industrial_merge` MCP tool in the Furnace.
- **T05:** Update `Integrator` persona and enable Governor dispatch loop for `APPROVED` tasks.
- **T06:** Final validation of CLI/Agent parity and archival integrity.
- **T07:** Decommission manual `forge merge` CLI command.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- Role Registration (T01): GIVEN the task state machine, WHEN checking permitted roles, THEN `AgentRole::Integrator` SHALL be recognized with permissions for registry, filesystem, and shell execution tools (e.g. `run_shell_command`).
- Service Integrity (T03): GIVEN the extracted `IndustrialMergeService`, WHEN a merge is requested, THEN it SHALL check dependencies and perform the git merge identically to the original `forge merge` CLI logic.
- Tool Execution (T04): GIVEN an `APPROVED` task, WHEN the `industrial_merge` MCP tool is called, THEN it SHALL execute the full industrial merge process and return a structured JSON success/failure report.
- Autonomous Integration (T05): GIVEN an `APPROVED` task, WHEN the Governor's dispatcher runs, THEN it SHALL spawn the `Integrator` agent to finalize the task in under 3 turns.
- Parity Check (T06): GIVEN two identical `APPROVED` tasks, WHEN one is merged via the CLI and one via the Integrator agent, THEN the resulting `main` branch state SHALL be identical.
- Command Removal (T07): GIVEN the compiled CLI, WHEN executing `forge merge`, THEN the system SHALL reject it as an unknown command, confirming autonomous integration is the sole path.

## 4. SUCCESS CRITERIA
- Manual `forge merge` uses the new centralized service.
- Integrator agent successfully merges an APPROVED task using the MCP tool.
- Zero divergence between manual and autonomous merge behavior.

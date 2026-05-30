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

## 3. SUCCESS CRITERIA
- Manual `forge merge` uses the new centralized service.
- Integrator agent successfully merges an APPROVED task using the MCP tool.
- Zero divergence between manual and autonomous merge behavior.

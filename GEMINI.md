# --- BEGIN FORGE BLOCK ---
# Forge Project Hints
- **Agnostic Context Protocol:** All agents receive task context via environment variables:
    - `${env.FORGE_TASK_ID}`: The current task ID (e.g., B0003-T07).
    - `${env.FORGE_WORKSPACE}`: The absolute path to the task's Git worktree.
- **Agent Specifications:** Role-specific instructions are stored in `forge/assets/agents/*.md`. These are the "Golden Specs" for the Forge swarm.
- **Source of Truth:** The Forge Production Protocol in `forge/protocol.md` is the absolute mandate for all agent behavior.
- **Registry Structure:**
    - `forge/specifications/`: Sxxxx numbered high-level Specifications.
    - `forge/registry/blueprints/`: Bxxxx Blueprints and their Txxx Task JSONs.
- **BDD Mandate (RE-31):** All functional requirements must include mandatory **BDD Scenarios (GIVEN/WHEN/THEN)** in the Edge Case Catalog.
- **TDD Pulse (RE-1 to RE-4):** Every task must follow the strict RED-GREEN-REFACTOR cycle. Write the test first based on the BDD scenarios!
- **Tooling (The Furnace):** Agents must use the attached MCP tools (e.g., `read_task`, `write_task`, `subagent`, `purity_check`) to interact with the facility.
- **Commit Standards:** Every commit must be prefixed with the Task ID (e.g., `feat(B0001-T01): ...`).
- **Gated Approval:** Agents do not perform merges. They transition tasks to `APPROVED` after all sub-pulses (Smith, Inspector, Auditor) pass.
# --- END FORGE BLOCK ---

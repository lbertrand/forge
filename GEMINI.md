# --- BEGIN FORGE BLOCK ---
# FORGE FACILITY CONTEXT

ENVIRONMENT:
- FORGE_TASK_ID: ${env.FORGE_TASK_ID}
- FORGE_WORKSPACE: ${env.FORGE_WORKSPACE}

SOURCES_OF_TRUTH:
- PROTOCOL: `forge/protocol.md` (Absolute mandate for all behavior)
- REGISTRY: `forge/registry/` (Primary state, Blueprints Bxxxx, Tasks Txxx)
- SPECIFICATIONS: `forge/specifications/` (Sxxxx, Architectural intent)
- AGENT_SPECS: `forge/assets/agents/*.md` (Role-specific directives)

CORE_MANDATES:
- REQUIREMENT_SYNTAX: All functional requirements MUST use EARS syntax.
- BDD_SCENARIOS: All scenarios MUST use GIVEN/WHEN/THEN format (RE-31).
- TDD_PULSE: Adhere strictly to RED-GREEN-REFACTOR cycle (RE-1 to RE-4). Write failing tests first.
- COMMIT_STANDARD: Prefix every commit with Task ID (e.g., `feat(B0001-T01): ...`) (RE-9).
- TOOLING: Agents MUST use provided MCP tools (e.g., `read_task`, `verify_ears`, `read_pulse_state`).
- APPROVAL_GATE: Agents DO NOT merge. Transition tasks to APPROVED only after all sub-pulses (Smith, Inspector, Auditor) pass.
# --- END FORGE BLOCK ---

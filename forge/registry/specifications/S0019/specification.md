# S0019: Industrial Merge Centralization & Autonomous Integration

## 1. STATEMENT OF INTENT
- INTENT: Centralize the "Industrial Merge" logic into a shared service to harden the manual CLI and eventually enable autonomous agent-led integration.
- SCOPE: Extraction of dependency checking, git merging, semantic resolution, and archival sweeps into `forge-core`. Refactoring of `forge merge` CLI and creation of the `Integrator` agent.
- GOAL: Ensure 100% parity between manual and autonomous integration while maintaining absolute Human-in-the-Loop (HITL) control.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Centralized Industrial Service
- Ubiquitous: The system SHALL provide a centralized `IndustrialMergeService` in `forge-core`.
- State-driven: WHILE processing a merge, the service SHALL verify all dependencies are `COMPLETED` or `DEPRECATED` before proceeding.
- Ubiquitous: The service SHALL perform an atomic transition: Git Merge (`--no-ff`) -> Archival Sweep -> Registry Sync.

### 2.2 CLI Hardening & Decommissioning
- Ubiquitous: The `forge merge` command SHALL be refactored to use the `IndustrialMergeService`.
- Ubiquitous: The manual command SHALL remain the primary integration method until the Integrator agent is verified.
- Event-driven: WHEN autonomous integration is validated, the manual `merge` subcommand SHALL be removed from the CLI.

### 2.3 Autonomous Integration (Phase 2)
- Event-driven: WHEN a task transitions to APPROVED (via HITL), the Governor SHALL spawn the Integrator agent if possible.
- Ubiquitous: The Integrator agent SHALL use the `industrial_merge` MCP tool (wrapping the core service) to finalize tasks.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Dependency Block: GIVEN an approved task with uncompleted dependencies, WHEN merge is attempted, THEN the service SHALL abort and report the missing requirements.
- Semantic Success: GIVEN a conflict only in `manifest.json`, WHEN merge is executed, THEN the service SHALL resolve it autonomously via `SemanticMergeEngine`.
- Atomic Failure: GIVEN a source code conflict, WHEN merge is executed, THEN the service SHALL rollback and preserve the `APPROVED` state for human intervention.

## 4. ARCHITECTURAL RATIONALE
- Approach: "Service-First" Centralization.
- Reasoning: Prevents divergence between what the CLI does and what the Agent does. Hardens the human's manual tools before attempting automation.

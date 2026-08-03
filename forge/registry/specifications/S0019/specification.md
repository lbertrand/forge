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

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Automatic resolution of source-code merge conflicts (per the Atomic Failure edge case — these are rolled back and left in `APPROVED` state for the Director to resolve manually).
- Non-Goal: Autonomous task approval — the Integrator agent only ever finalizes tasks a human has already promoted to `APPROVED`; the service itself never decides a task is ready to merge.
- Non-Goal: Concurrent/parallel execution of multiple industrial merges — the service performs one atomic Git Merge → Archival Sweep → Registry Sync transition per task, sequentially.

### 4.2 Technical Constraints (RE-35)
- `git2` / shell `git` invocations (`--no-ff` merges): existing dependency carried over from the prior `forge merge` implementation; no new approval needed for centralization into `forge-core`.
- `SemanticMergeEngine` / `json-patch`: existing dependency (approved per S0014) reused to autonomously resolve conflicts confined to `manifest.json`.
- MCP tool schema (`crates/furnace-mcp/src/tools/registry.rs`): the `industrial_merge` tool accepts only a single required `global_id` string parameter and returns a structured JSON success/failure report — no free-form merge parameters are exposed to the calling agent.

### 4.3 Architectural Rationale
- Selected Approach: "Service-First" Centralization — extract the merge logic into a shared `IndustrialMergeService` in `forge-core`, with both the manual `forge merge` CLI and the autonomous `Integrator` agent calling through the identical code path.
- Alternatives Considered: Building the Integrator agent directly against a separate, agent-specific merge implementation — discarded because it would let CLI and agent behavior diverge over time, undermining the 100% parity goal (Statement of Intent).
- Expected Consequences: The manual CLI path must be hardened and proven correct first, since the agent path depends entirely on it; any future fix to merge logic automatically applies to both callers, but a defect in the shared service equally affects both.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- Service Parity: The `Integrator` agent's autonomous path and the (now-decommissioned) manual `forge merge` CLI path both execute through the identical `IndustrialMergeService` code, guaranteeing 100% parity between manual and autonomous integration.
- Dependency Gate: 0 merges proceed for a task while any of its dependencies are not `COMPLETED` or `DEPRECATED`.
- Semantic Autonomy: `manifest.json`-only conflicts are resolved automatically by the `SemanticMergeEngine` without human intervention.
- Atomic Rollback: Source-code conflicts trigger a full rollback that leaves the task in `APPROVED` state, with 0 partial merges landing on `main`.
- Autonomous Dispatch: The Governor's dispatcher spawns the `Integrator` agent for every `APPROVED` task and completes finalization via the `industrial_merge` MCP tool in under 3 turns.
- Full Decommissioning: The manual `forge merge` CLI subcommand is removed from `forge-cli`; the `industrial_merge` MCP tool is the sole remaining integration entry point.

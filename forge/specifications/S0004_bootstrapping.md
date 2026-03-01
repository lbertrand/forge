# S0004: SELF-BOOTSTRAPPING PLAN
Status: APPROVED
This document outlines the "Primordial Pulse"—the sequence of steps required for Forge to build itself from a manual foundation into an autonomous agency.

## Phase 0: Manual Foundation (COMPLETE)
Before the agency can operate, the human Director must establish the environment.
- [x] Create `docs/forge.md` (PRD) and `docs/protocol.md`.
- [x] Create `forge/` directory structure.
- [x] Define **The Analyst** recipe in `.goose/recipes/analyst.yaml`.
- [x] Establish `.goosehints` for protocol enforcement.

## Phase 1: Vision Formalization (COMPLETE)
The Director launches a Goose session using the **Analyst** recipe.
- [x] Input: `docs/forge.md`, `docs/protocol.md`.
- [x] Process: The Analyst distills requirements into EARS syntax.
- [x] Output: `forge/specifications/S0000_vision.md`.
- [x] Success: `planner.yaml` recipe created and verified for Phase 2.

## Phase 2: Infrastructure Planning (COMPLETE)
The Director launches a Goose session using the **Planner** recipe.
- [x] Output: `S0001` (Infrastructure), `S0002` (Operational Excellence), `S0003` (Crisis Management).
- [x] Output: Initial Registry (Manifest, Blueprints B0001-B0003, Tasks).
- [x] Exit Condition: A validated task list for the initial build.

## Phase 3: Ignition (COMPLETE)
The Director manually initializes the Rust environment.
- [x] Action: `cargo init --workspace` (`core`, `cli`, `furnace`).
- [x] Action: Implement **Skeleton CLI** with basic orchestration hooks.

## Phase 4: First Pour (COMPLETE)
The Director invokes **The Smith** to implement the infrastructure.
- [x] **Registry Foundation**: Atomic Read/Write/Validation.
- [x] **Smart Launcher**: Background Furnace auto-ignition.
- [x] **Communication Layer**: MCP Server (JSON-RPC/SSE) and Toolsets.
- [x] **Orchestration Loop**: `vision`, `plan`, `work`, and `review` commands.
- [x] **Facility Evolution**: `update` command for protocol/recipe sync.

## Phase 5: Escape Velocity (COMPLETE)
Transition to autonomous implementation of the facility's own secondary agents.
- [x] **Autonomous Operation**: Implement first generation of operational agents (Analyst, Planner, Foreman).
- [x] **The Quality Gate**: Build and refine Inspector, Auditor, and Chief recipes autonomously.
- [x] **Continuous Production**: Implement `forge work --continuous` for non-blocking autonomy.
- [x] **Integration**: Implement `forge merge` for automated worktree pruning and integration.

## Phase 6: Level 4 Autonomy (ACTIVE)
The transition to a zero-dependency, self-evolving software manufacturing facility.
- [ ] **Facility Agent**: Replaces hardcoded Rust orchestration with cognitive reasoning (B0003-T14).
- [ ] **The Anvil Engine**: Implement native Rust-based execution to remove the `goose` binary dependency (S0003).
- [ ] **Autonomous Release**: Implement the Integrator agent for conflict resolution and global integration.
- [ ] **Self-Evolution**: The facility begins to monitor its own protocol adherence and evolves its own toolset (Toolsmith).

## Phase 7: Verified Manufacturing Upgrade (ACTIVE)
The transition to a mathematically provable, adversarial software manufacturing pipeline.
- [x] **Verified Protocols**: Upgrade `S0000` and `protocol.md` to include Adversarial Review and Architectural Purity (RE-27 to RE-29).
- [x] **Verification-First Design**: Update all Recipes and Specifications to include Edge Case and Provable Properties catalogs.
- [/] **Formal Hardening**: Integrate `Kani` and `Proptest` into the project stack and quality gates.
- [ ] **Context Isolation**: Implement the Fresh Context Mandate for all reviewing sub-agents.

## 🛠️ Recipe Propagation (The Chain of Creation)
1. **Director** (Manual) -> creates **Analyst** Recipe.
2. **Analyst** (Phase 1) -> creates **Planner** Recipe.
3. **Planner** (Phase 2) -> creates **Smith, Inspector, Auditor, and Foreman** Recipes.
4. **The Smith/Foreman** (Phase 5) -> Refines all recipes as high-fidelity, industrial artifacts.

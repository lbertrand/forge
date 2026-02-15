# FORGE: SELF-BOOTSTRAPPING PLAN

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
- [x] Refinement: Integrated Smart Launcher, Recursive Feedback, and Chief Review Package requirements.
- [x] Output: `forge/specifications/S0000_vision.md`.
- [x] Exit Condition: Director approval of `S0000`.
- [x] Success: `planner.yaml` recipe created and verified for Phase 2.

## Phase 2: Infrastructure Planning (COMPLETE)
The Director launches a Goose session using the **Planner** recipe.
- [x] Input: `S0000`.
- [x] Process: Decompose the CLI and MCP Server (The Furnace) into technical requirements.
- [x] Output: 
    - `forge/specifications/S0001_infrastructure.md`.
    - `forge/specifications/S0002_operational_excellence.md`.
    - `forge/specifications/S0003_integration_crisis.md`.
    - `forge/registry/manifest.json` (Updated).
    - `forge/registry/blueprints/B0001/` (Infrastructure Foundation).
    - `forge/registry/blueprints/B0002/` (Operational Excellence).
    - `forge/registry/blueprints/B0003/` (Integration & Crisis).
- [x] Exit Condition: A validated task list for the initial build.

## Phase 3: Ignition (COMPLETE)
The Director manually initializes the Rust environment to provide a target for the agents.
- [x] Action: `cargo init --workspace`.
- [x] Action: Create `crates/forge-core`, `crates/forge-cli`, and `crates/the-furnace` (Rust 2024).
- [x] Action: Implement a **Skeleton CLI** with a basic `forge init` command. This provides the structural "hooks" for the Smith to implement real logic later.

## Phase 4: First Pour (COMPLETE)
The Director (acting as Foreman) invokes **The Smith** to implement the infrastructure.
- [x] **Registry Foundation**: Implement Atomic Read/Write/Validation (T01-T04).
- [x] **Smart Launcher**: Implement background Furnace with auto-ignition and stop (T03, T12).
- [x] **Operational Safety**: Implement Test Sandbox and Workspace Sanitization (T09, T10).
- [x] **Industrial Architecture**: Modular CLI refactor and Dynamic Task Discovery (T07, T11).
- [x] **Communication Layer**: Implement MCP Server (JSON-RPC/SSE) and Toolsets (T13-T17).
- [x] **Industrial Hardening**: Implement Computed Status Engine and Registry Validation (T24, T28).
- [x] **Orchestration Loop**: Implement `vision`, `plan`, `work`, and `review` commands (T21).
- [x] **QA Gate**: In this phase, the **Director** acts as the manual Inspector and Auditor, verifying the TDD Pulse and approving merges.
- [x] **Facility Evolution**: Implement the `update` command for protocol/recipe synchronization (T27).

## Phase 5: Escape Velocity (ACTIVE)
Once the **Orchestration Loop** is complete and the **Foreman Recipe** is defined, we transition to:
- [x] **Autonomous Operation**: Implement the first generation of operational agents (Analyst, Planner, Foreman).
- [x] `forge work`: To build the Inspector, Auditor, and Chief recipes autonomously.
- [ ] `forge merge`: To integrate approved tasks into the main branch via the automated facility.
- [ ] **Self-Correction**: The facility begins to monitor its own protocol adherence (Coverage, TDD Pulse, Static Analysis).

## 🛠️ Recipe Propagation (The Chain of Creation)
To minimize manual intervention, recipes are created hierarchically:
1. **Director** (Manual) -> creates **Analyst** Recipe.
2. **Analyst** (Phase 1) -> creates **Planner** Recipe.
3. **Planner** (Phase 2) -> creates **Smith, Inspector, Auditor, and Foreman** Recipes.
4. **The Smith** (Phase 4) -> Refines all recipes as code-level artifacts.

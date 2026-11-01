# S0025: Interactive Specification & Task Explorer CLI

## 1. STATEMENT OF INTENT
- INTENT: Provide a dedicated interactive CLI command (`forge explore`) powered by `dialoguer` that enables the Director to browse active and archived specifications, inspect blueprint and task trees with full task counters and dependencies, and read specification, blueprint, and task markdown definitions in a three-level drill-down loop without cluttering the fast `forge status` overview.
- SCOPE: Covers `crates/forge-cli/src/cli.rs`, `crates/forge-cli/src/app.rs`, `crates/forge-cli/src/commands/mod.rs`, `crates/forge-cli/src/lib.rs`, and the new `crates/forge-cli/src/commands/explore/` module (`mod.rs`, `model.rs`, `render.rs`, `tests.rs`).
- GOAL: Deliver an ergonomic, zero-new-dependency interactive specification and task explorer with 100% pure model testability and full shell coverage via an injectable `ExplorerPrompter` trait.
- CLOSED LOOP (RE-79): User invokes `forge explore [--all] [SPEC_ID]` -> CLI loads `manifest.json` with computed runtime statuses and builds a schedule-ordered catalog -> User selects a specification in Level 1 -> CLI renders the expanded blueprint/task tree and Level 2 drill-down menu -> User selects a task, blueprint, or specification document -> CLI renders the Level 3 markdown artifact and loops back until exit.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Core Capabilities
- Ubiquitous: The Forge CLI SHALL expose a `forge explore` subcommand accepting an optional positional `specification_id` argument and an optional `--all` (`-a`) flag.
- State-driven: WHILE `--all` is not active in Level 1, the explorer SHALL display active specifications (`IMPLEMENTATION`, `APPROVED`, `DRAFT`, `PROPOSED`) ordered by `production_schedule` precedence followed by remaining active specifications sorted by ID, alongside an interactive toggle option to show or hide `VERIFIED` and `DEPRECATED` specifications.
- State-driven: WHILE `--all` is active or toggled on by the user, the explorer SHALL include `VERIFIED` and `DEPRECATED` specifications in the Level 1 picker.
- Ubiquitous: The Level 1 specification picker SHALL format each specification entry with its ID, title, computed status, progress bar, completed/total task count, status breakdown (`ready`, `in_progress`, `pending`), and blueprint count.
- Event-driven: WHEN the user selects a specification in Level 1 or invokes `forge explore <SPEC_ID>` directly, the system SHALL transition to Level 2 and render the specification's full blueprint and task tree including every blueprint's status, progress bar, and task counts, and every task's ID, title, computed status, active pulse phase, `depends_on`, and `blocks` relationships.
- Event-driven: WHEN Level 2 is active, the system SHALL present an interactive `dialoguer::Select` menu containing entries for each task (`[Bxxx-Tzz]`), each blueprint (`[Bxxx]`), viewing the specification markdown (`specification.md`), returning to Level 1 (`<- Back to Specifications`), and exiting (`Exit`).
- Event-driven: WHEN the user selects a task, blueprint, or specification document in Level 2, the system SHALL transition to Level 3, read the corresponding markdown file via `forge_core::registry` (`read_task_definition`, `read_blueprint`, or `read_specification`), render its contents to the output writer, and prompt to return to Level 2 (`<- Back to Specification`) or exit.
- Event-driven: WHEN the user cancels any `dialoguer::Select` prompt (pressing `Esc` or `q`, returning `None`), the system SHALL step back one navigation level or exit cleanly with code 0 when at Level 1.

### 2.2 Operational Lifecycle (RE-80)
- Event-driven: WHEN `forge explore` is invoked in an initialized Forge workspace, the system SHALL load `forge/registry/manifest.json` and populate live computed task statuses and pulse phases from `forge/_runtime/tasks`.
- Ubiquitous: The system SHALL provide persistent read-only access via `forge explore` to inspect all specifications, blueprints, and tasks without mutating registry state or requiring the Furnace daemon to be running.
- State-driven: WHILE browsing in Level 1, Level 2, or Level 3, the system SHALL display clear status indicators, progress bars, and task count summaries for the active selection.
- Unwanted: IF `forge/registry/manifest.json` is missing, IF a requested `<SPEC_ID>` does not exist in the manifest, or IF an underlying markdown definition file is missing on disk, the system SHALL display an actionable error or recovery message without panicking.

### 2.3 Observable Presentation & Four-State Surface (RE-79, RE-81)
- Ubiquitous: The system SHALL present the interactive explorer at the `forge explore` CLI command entrypoint wired through `crates/forge-cli/src/cli.rs` and `crates/forge-cli/src/app.rs`.
- State-driven: WHILE the manifest contains no specifications matching the current filter, the system SHALL display an informative empty-state message and, if archived specifications exist, offer to toggle `--all` before exiting cleanly.
- State-driven: WHILE loading registry and runtime pulse state at command startup, the system SHALL resolve computed statuses synchronously before rendering the interactive prompt.
- Event-driven: WHEN the user navigates across Level 1, Level 2, and Level 3, the system SHALL render populated specification summaries, expanded blueprint/task trees, and markdown definitions.
- Unwanted: IF an invalid `<SPEC_ID>` is supplied on the command line or a markdown artifact is missing on disk, the system SHALL render an actionable error message and recovery path.
- Ubiquitous: The system SHALL render the interactive terminal layout adhering to the following wireframe reference:

```text
+---------------------------------------------------------------------------------------+
| Forge Specification Explorer: Forge (v1.0.0)                                          |
| Showing: Active Specifications (4 active, 20 verified hidden)                         |
|                                                                                       |
| ? Select a specification to explore (Esc/q to exit) >                                 |
| > [S0022] Stateless MCP 2.0 & Cryptographic Identity — IMPLEMENTATION                 |
|           [□□□□□□□□□□] 0% (0/4 done • 1 ready • 3 pending • 1 blueprint)              |
|   [S0004] Agent Orchestration (The Anvil) — IMPLEMENTATION                            |
|           [■□□□□□□□□□] 9% (2/22 done • 9 ready • 9 pending • 5 blueprints)            |
|   [Show Verified / Archived Specifications (20)]                                      |
|   [Exit]                                                                              |
+---------------------------------------------------------------------------------------+
| Specification Detail: [S0022] Stateless MCP 2.0 & Cryptographic Identity              |
| Status: IMPLEMENTATION [□□□□□□□□□□] 0% (0/4 completed, 1 ready, 3 pending)            |
|   └─ [B001] Stateless MCP 2.0 & Cryptographic Identity Core — IMPLEMENTATION          |
|      [□□□□□□□□□□] 0% (0/4 completed, 1 ready, 3 pending)                              |
|        ├─ [T01] Ephemeral Ed25519 Key Generation & Orchestrator Context: READY        |
|        ├─ [T02] Stateless Request Authenticator, Dynamic Port & /mcp Route: PENDING   |
|        │        (depends_on: T01)                                                     |
|        ├─ [T03] MCP 2.0 Protocol Handler, STDIO Decommissioning: PENDING              |
|        │        (depends_on: T02)                                                     |
|        └─ [T04] RealExecutor Ephemeral MCP Injection & Security Suite: PENDING        |
|                 (depends_on: T03)                                                     |
|                                                                                       |
| ? Inspect artifact or navigate >                                                      |
| > 📖 Task [B001-T01] Ephemeral Ed25519 Key Generation & Orchestrator Context (READY)  |
|   📖 Task [B001-T02] Stateless Request Authenticator, Dynamic Port & /mcp Route       |
|   📐 Blueprint [B001] Stateless MCP 2.0 & Cryptographic Identity Core                 |
|   📜 Specification [S0022] Document (specification.md)                                |
|   <- Back to Specifications                                                           |
|   Exit                                                                                |
+---------------------------------------------------------------------------------------+
```

### 2.4 End-to-End User Verification Walkthrough (RE-79, RE-80)
1. Step 1 (Cold Launch): User invokes `forge explore` in a Forge workspace.
2. Step 2 (Navigation): CLI displays the Level 1 specification picker ordered by `production_schedule` with task and blueprint counts; user selects `S0022` (or toggles archived specifications).
3. Step 3 (Initial Observation): CLI renders the Level 2 expanded tree for `S0022`, showing all blueprints (`B001`), task counts, and every task (`T01`–`T04`) with titles, statuses, and `depends_on` chains.
4. Step 4 (Execution): User selects `Task [B001-T01]` from the Level 2 drill-down menu to inspect its markdown definition, then selects `<- Back to Specification` and `<- Back to Specifications`.
5. Step 5 (Final Observation): User observes the full markdown content of `T01.md` in Level 3, returns cleanly through Level 2 and Level 1, and exits with status 0.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Schedule Priority Ordering: GIVEN a manifest with `production_schedule: ["S0022", "S0004"]` and unscheduled active specification `S0025` WHEN Level 1 items are built THEN `S0022` appears first, `S0004` second, and `S0025` third.
- Active Filter Excludes Verified By Default: GIVEN a manifest with active specification `S0022` and verified specification `S0001` WHEN `forge explore` runs without `--all` THEN only `S0022` is listed initially alongside a toggle action to reveal `S0001`.
- Direct Spec ID Jump: GIVEN `forge explore S0004` is invoked WHEN the command starts THEN Level 1 is bypassed and the explorer opens directly in Level 2 for `S0004`.
- Unknown Spec ID Error: GIVEN `forge explore S9999` is invoked for a nonexistent ID WHEN the command runs THEN it returns an actionable error stating `Specification 'S9999' not found in manifest`.
- Missing Markdown Recovery: GIVEN a task entry exists in `manifest.json` but its `T01.md` file is missing on disk WHEN the user selects `T01` in Level 2 THEN Level 3 renders an actionable warning message instead of failing or crashing the explorer loop.
- Escape Navigation: GIVEN the user is at Level 3 or Level 2 WHEN the prompter returns `None` (user presses `Esc` or `q`) THEN the explorer steps back to the parent level and exits cleanly when `None` is returned at Level 1.

### 3.2 Provable Properties (Invariants)
- P-1 (Task Counter Conservation): For every specification and blueprint summary, `completed_or_deprecated + ready + in_progress + pending + other_active == total_tasks`.
- P-2 (Read-Only Integrity): Running `forge explore` across any sequence of selections never mutates `manifest.json`, task definitions, or `_runtime` files.
- P-3 (No Furnace Dependency): `forge explore` executes without spawning or locking the background Furnace MCP server.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Modifying `forge status` output or adding interactive prompts to `forge status`.
- Non-Goal: Editing specifications, blueprints, or tasks or transitioning task statuses from inside `forge explore` (it is strictly a read-only explorer).
- Non-Goal: Introducing full-screen alternate-buffer TUI crates such as `ratatui` or `crossterm`.

### 4.2 Technical Constraints (RE-35)
- Existing Dependencies Only: Uses `dialoguer` (`0.12`), `console` (`0.16`), and `clap` (`4.6`) already declared in `Cargo.toml`. Zero new external crates are added.

### 4.3 Architectural Rationale
- Selected Approach: Dedicated `forge explore` subcommand using `dialoguer::Select` behind an injectable `ExplorerPrompter` trait, paired with pure catalog/tree view-models and writer-based rendering.
- Alternatives Considered: Embedding exploration flags into `forge status` — discarded because `forge status` is designed as a fast, one-shot dashboard overview rather than an interactive drill-down loop.
- Expected Consequences: Keeps `forge status` fast and focused while giving the Director an interactive multi-level explorer that is 100% testable via scripted prompt sequences.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- `forge explore` launches an interactive Level 1 specification picker showing active specifications ordered by `production_schedule` with task and blueprint counts.
- `forge explore --all` (and the interactive toggle) includes `VERIFIED` and `DEPRECATED` specifications.
- `forge explore <SPEC_ID>` opens Level 2 directly for the target specification.
- Selecting any specification in Level 1 displays its full blueprint and task tree (including non-implementation blueprints and task dependencies) and allows drilling into `task.md`, `blueprint.md`, and `specification.md` in Level 3.
- All unit, integration, modularity (<500 lines per source file), clippy, formatting, and coverage gates pass.

# B001: Interactive Specification & Task Explorer

## 1. OBJECTIVE
- INTENT: Satisfies S0025 by implementing the `forge explore` CLI command, its `ExplorerPrompter` interactive trait boundary, pure catalog and task-counter view models, expanded blueprint/task tree renderer, and three-level drill-down loop (`Specification Picker -> Spec Tree & Artifact Picker -> Markdown Viewer`).
- GOAL: Provide a deterministic, zero-new-dependency interactive CLI explorer in `crates/forge-cli/src/commands/explore/` with full unit and integration test coverage.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
The implementation is decomposed into modular files under `crates/forge-cli` (each < 500 lines per RE-28):
1. **CLI Definition & App Dispatcher (`crates/forge-cli/src/cli.rs`, `crates/forge-cli/src/app.rs`, `crates/forge-cli/src/commands/mod.rs`)**:
   - Adds `Commands::Explore { specification_id: Option<String>, #[arg(long, short)] all: bool }` to `Commands`.
   - Routes `Commands::Explore` in `app::run_internal_with_deps` without acquiring a Furnace lock (`needs_furnace = false`).
2. **Explorer View Models & Catalog (`crates/forge-cli/src/commands/explore/model.rs`)**:
   - Pure data structures computing task and blueprint breakdowns (`TaskCounts`, `SpecSummary`, `BlueprintSummary`, `Level1Action`, `Level2Action`, `Level3Action`).
   - Schedule-aware filtering and sorting: active specifications (`Implementation`, `Approved`, `Draft`, `Proposed`) ordered by `manifest.production_schedule` position then ID; optional inclusion of `Verified` and `Deprecated` specifications.
3. **Tree & Artifact Renderer (`crates/forge-cli/src/commands/explore/render.rs`)**:
   - Renders Level 1 header and formatted `dialoguer::Select` labels with status, progress bar, task counts (`done/total`, `ready`, `in_progress`, `pending`), and blueprint count.
   - Renders Level 2 full specification tree: unlike `status/detail.rs` (which collapses non-`IMPLEMENTATION` blueprints), `explore/render.rs` expands all blueprints and all tasks in the selected specification, displaying `[Tzz] Title: STATUS (PHASE)` and `depends_on` / `blocks` metadata.
   - Renders Level 3 markdown artifact view with a framed header (`Specification [Sxxxx]`, `Blueprint [Sxxxx-Byyy]`, or `Task [Sxxxx-Byyy-Tzz]`) and graceful fallback text when a file is absent on disk.
4. **Interactive Loop & Prompter Trait (`crates/forge-cli/src/commands/explore/mod.rs`)**:
   - Defines `ExplorerPrompter` trait with `DialoguerPrompter` (wrapping `dialoguer::Select::with_theme(&ColorfulTheme::default()).interact_opt()`) and `ScriptedPrompter` for deterministic testing.
   - Implements the state machine loop across Level 1 (`SelectSpec`), Level 2 (`InspectSpec(String)`), and Level 3 (`ViewArtifact(ArtifactTarget)`).

### 2.2 Interface Contracts (RE-29)
- **CLI Variant (`crates/forge-cli/src/cli.rs`)**:
  ```rust
  /// Interactively explore specifications, blueprints, and tasks
  Explore {
      /// Optional Specification ID to inspect directly (e.g., S0004)
      specification_id: Option<String>,
      /// Include verified and deprecated specifications
      #[arg(long, short)]
      all: bool,
  }
  ```
- **Prompter Trait (`crates/forge-cli/src/commands/explore/mod.rs`)**:
  ```rust
  pub trait ExplorerPrompter {
      fn select(&mut self, prompt: &str, items: &[String], default: usize) -> anyhow::Result<Option<usize>>;
  }
  ```
- **Model Types (`crates/forge-cli/src/commands/explore/model.rs`)**:
  ```rust
  #[derive(Debug, Clone, PartialEq, Eq, Default)]
  pub struct TaskCounts {
      pub total: usize,
      pub completed: usize,
      pub ready: usize,
      pub in_progress: usize,
      pub pending: usize,
      pub other_active: usize,
  }

  #[derive(Debug, Clone, PartialEq, Eq)]
  pub enum Level1Choice {
      SelectSpec(String),
      ToggleShowAll,
      Exit,
  }

  #[derive(Debug, Clone, PartialEq, Eq)]
  pub enum ArtifactTarget {
      Specification { spec_id: String },
      Blueprint { spec_id: String, blueprint_id: String },
      Task { spec_id: String, blueprint_id: String, task_id: String },
  }

  #[derive(Debug, Clone, PartialEq, Eq)]
  pub enum Level2Choice {
      ViewArtifact(ArtifactTarget),
      BackToSpecs,
      Exit,
  }
  ```
- **Entrypoints (`crates/forge-cli/src/commands/explore/mod.rs`)**:
  - `pub fn run(cwd: PathBuf, specification_id: Option<String>, show_all: bool) -> anyhow::Result<()>`
  - `pub fn run_with_writer_and_prompter<W: std::io::Write, P: ExplorerPrompter>(cwd: PathBuf, specification_id: Option<String>, show_all: bool, writer: &mut W, prompter: &mut P) -> anyhow::Result<()>`

### 2.3 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- Terminal Selection Prompt: Trait: `ExplorerPrompter` | Real impl: `DialoguerPrompter` in `crates/forge-cli/src/commands/explore/mod.rs` | Test double: `ScriptedPrompter` (VecDeque of `Option<usize>`)
- Terminal Output Stream: Trait: `std::io::Write` | Real impl: `std::io::Stdout` | Test double: `Vec<u8>` buffer
- Registry File Readers: Existing `forge_core::registry::{read_manifest, read_specification, read_blueprint, read_task_definition}` operating on `project_root: &Path`.

### 2.4 Integration, Mounting & Routing Architecture (RE-81, RE-82, RE-83, RE-84)
- Explore CLI Command & Interactive Controller:
  - Parent Mount File: `crates/forge-cli/src/cli.rs`, `crates/forge-cli/src/app.rs`, `crates/forge-cli/src/commands/mod.rs`
  - Mount Point / Shell: `Commands::Explore` matched in `app::run_internal_with_deps`
  - Route / Command: `forge explore [--all|-a] [SPEC_ID]`
  - Call-Chain Trace: `crates/forge-cli/src/main.rs::main` -> `crates/forge-cli/src/lib.rs::main_with_args` -> `crates/forge-cli/src/app.rs::run_internal_with_deps` -> `crates/forge-cli/src/commands/explore::run_with_writer_and_prompter`
  - Event / Trigger: User runs `forge explore` in terminal
  - Visual Mock Reference: Section 2.3 wireframe in Specification S0025

### 2.5 Hyrum's Law Awareness
- ANSI Styling in Non-TTY Buffers: Consistent with `status`, tests and non-interactive writers inspect plain content via `console::strip_ansi_codes` so color theme adjustments do not break behavioral assertions.
- Task Status Ordering: Blueprints and tasks within a specification preserve their declaration order from `manifest.json`, while Level 1 specifications follow `production_schedule` priority first and lexicographical `spec.id` second.

### 2.6 External Dependencies (RE-35)
- `dialoguer` (`0.12`), `console` (`0.16`), `clap` (`4.6`): Already present in workspace `Cargo.toml`. No new dependencies added.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- Schedule Priority Ordering: GIVEN a manifest with `production_schedule: ["S0022", "S0004"]` and active specification `S0025` WHEN Level 1 choices are constructed THEN `S0022` is listed before `S0004`, which is listed before `S0025`.
- Toggle Verified Specifications: GIVEN a manifest with 1 active specification and 2 verified specifications WHEN the user selects `Show Verified / Archived Specifications` in Level 1 THEN the Level 1 menu refreshes to display all 3 specifications and offers `Hide Verified / Archived Specifications`.
- Empty Active Registry With Archived Specs: GIVEN a manifest where all specifications are `VERIFIED` and `--all` is false WHEN `forge explore` runs THEN it informs the user that no active specifications are in progress and allows toggling archived specifications or exiting.
- Direct Specification Jump: GIVEN `forge explore S0004` is executed WHEN the command starts THEN it skips Level 1 and renders the Level 2 full blueprint and task tree for `S0004`.
- Unknown Specification Error: GIVEN `forge explore S9999` is executed WHEN `S9999` does not exist in `manifest.json` THEN the command returns an error containing `Specification 'S9999' not found in manifest`.
- Full Blueprint Expansion: GIVEN a specification with both `IMPLEMENTATION` and `APPROVED` or `VERIFIED` blueprints WHEN rendered in Level 2 THEN every blueprint expands its constituent tasks with `[Tzz] Title`, status, phase, `depends_on`, and `blocks`.
- Level 3 Artifact Inspection and Return: GIVEN the user is in Level 2 for `S0022` WHEN the user selects `Task [B001-T01]` THEN Level 3 prints the markdown contents of `T01.md` and selecting `Back` returns the user to Level 2 for `S0022`.
- Missing Artifact File Recovery: GIVEN `S0022-B001-T01` is in `manifest.json` but `T01.md` is missing from disk WHEN selected in Level 2 THEN Level 3 writes a clear warning message and still presents the `Back to Specification` menu option.
- Escape Key Cancellation: GIVEN the user is at Level 3, Level 2, or Level 1 WHEN the prompter returns `None` (simulating `Esc` or `q`) THEN Level 3 returns to Level 2, Level 2 returns to Level 1, and Level 1 exits with `Ok(())`.

### 3.2 Provable Properties (Invariants)
- P-1 (Task Count Partitioning): For any `TaskCounts` computed from a slice of `TaskEntry`, `completed + ready + in_progress + pending + other_active == total`.
- P-2 (Read-Only Execution): `run_with_writer_and_prompter` performs zero write operations to `forge/registry` or `forge/_runtime`.

## 4. SUCCESS CRITERIA
- `forge explore` is registered in `cli.rs`, dispatched in `app.rs`, and verified in `lib.rs` subcommand tests.
- Level 1 displays schedule-ordered specifications with accurate task and blueprint counters and supports toggling verified/archived specs.
- Level 2 expands all blueprints and tasks for a selected specification and provides interactive selection of tasks, blueprints, and the specification document.
- Level 3 renders markdown definitions for tasks, blueprints, and specifications with graceful missing-file recovery.
- All workspace quality gates pass with zero warnings.

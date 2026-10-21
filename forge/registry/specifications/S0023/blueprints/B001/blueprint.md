# B001: Asynchronous Model & Quota Lifecycle Core

## 1. OBJECTIVE
- INTENT: Satisfies Specification S0023 by implementing an asynchronous, cache-first model and quota lifecycle engine featuring version-safe model category discrimination, reset-time scheduling, interactive non-blocking background refresh in `forge status`, global exhaustion handling, and reactive pulse recovery during `forge work`.
- GOAL: Reduce cold `forge status` execution latency to < 50ms, eliminate false-positive reclassifications caused by sub-model exhaustion (e.g. Gemini 4 Argon), proactively re-evaluate models when quota reset timestamps elapse, ensure zero LLM calls when 100% of models are exhausted, and cleanly exit `forge work` without human prompts on global exhaustion.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
The engine decouples synchronous CLI command execution from external provider quota and model discovery:
- **Pure Core Model Resolution & Version-Safe Discrimination (`crates/forge-core/src/pure/model_resolution.rs`)**:
  - Implements `QuotaCache` data structure tracking `last_fetched_epoch`, `next_earliest_reset`, and quota items.
  - Implements `are_all_quotas_exhausted(quotas: &[ModelQuotaInfo]) -> bool`. When true, bypasses LLM prompt generation entirely and invalidates the matrix.
  - Replaces broad substring matching with version-safe tier matching: separates `gemini-4-argon*` from general `gemini-3.8*`, and exact versions for `claude-*` (`claude-opus-5-5`, `claude-sonnet-5-5`) and `gpt-*` (`gpt-oss-120b`).
  - Implements pure functions `parse_reset_time_epoch` and `is_quota_cache_stale`.
- **Persistent Quota Cache & Reactive Pulse Recovery (`crates/forge-cli/src/commands/work/`)**:
  - Manages `forge/_runtime/quota_cache.json` and `forge/_runtime/persona_matrix.json`.
  - In `errors.rs`, intercepts 429/ResourceExhausted errors: invalidates `persona_matrix.json` and flags the exhausted model in `quota_cache.json`.
  - If all quotas are exhausted, logs a clean terminal message displaying the earliest reset timestamp and returns `WorkerResult::Shutdown` without prompting the user to respawn.
  - In `ready.rs` and `orchestrator.rs`: before prompting the human `[Y/n]` to re-run the pulse, reactively re-evaluates the matrix against available non-exhausted models and logs reassigned persona models.
- **Asynchronous Status Dashboard & Background Refresh (`crates/forge-cli/src/commands/status/`)**:
  - `status::run`: Immediately reads and renders the cached status dashboard (< 50ms).
  - Displays global quota exhaustion and earliest reset time if all models are at 0%.
  - If `is_quota_cache_stale` returns true and standard output is an interactive terminal: spawns a non-blocking asynchronous task to execute `agy /usage` and `agy models`.
  - Displays a clean background spinner line (`⠋ Refreshing live quota in background...`), replaces it upon completion with updated statistics, and writes the updated cache to disk.
  - When non-interactive or piped, skips background refresh and returns cached metrics instantly.

### 2.2 Interface Contracts (RE-29)
- **QuotaCache Schema**:
  ```rust
  #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
  pub struct QuotaCache {
      pub last_fetched_epoch: u64,
      pub next_earliest_reset: Option<u64>,
      pub quotas: Vec<ModelQuotaInfo>,
  }
  ```
- **Global Exhaustion Evaluation**:
  `pub fn are_all_quotas_exhausted(quotas: &[ModelQuotaInfo]) -> bool`
- **Staleness Evaluation**:
  `pub fn is_quota_cache_stale(cache: &QuotaCache, now_epoch: u64, ttl_secs: u64) -> bool`
- **Reset Time Parsing**:
  `pub fn parse_reset_time_epoch(reset_time_str: &str) -> Option<u64>`
- **Version-Safe Exhaustion Evaluation**:
  `pub fn is_model_exhausted(model_id: &str, usage_list: &[ModelQuotaInfo]) -> bool`
- **Reactive Invalidation Contract**:
  `pub fn invalidate_persona_matrix(runtime_dir: &Path) -> Result<()>`
- **Reclassification & Observable Notification**:
  `pub fn reclassify_with_notification(runtime_dir: &Path, bin_path: &str, quota_provider: &dyn ModelQuotaProvider, tx: &UnboundedSender<String>) -> Result<Option<PersonaMatrix>>`

### 2.3 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- Model & Quota Discovery: Trait: `ModelQuotaProvider` | Real impl: `CLIModelQuotaProvider` | Test double: `MockModelQuotaProvider` / `NoopModelQuotaProvider`
- File System State: Trait/Abstraction: `QuotaCache::read_from_file` / `write_to_file` on `forge/_runtime/quota_cache.json`

### 2.4 Integration, Mounting & Routing Architecture (RE-81, RE-82, RE-83, RE-84)
- **Status Command & Background Refresh**:
  - Parent Mount File: `crates/forge-cli/src/commands/status/mod.rs`
  - Mount Point / Shell: CLI Subcommand `forge status`
  - Route / Command: `forge status`
  - Call-Chain Trace: `crates/forge-cli/src/main.rs -> commands::status::run() -> status/mod.rs -> read cached quota & matrix -> render dashboard -> if stale: spawn background refresh -> update terminal & persist`
  - Event / Trigger: User executes `forge status`
  - Visual Mock Reference: Section 2.3 of S0023
- **Governor In-Pulse Error Recovery**:
  - Parent Mount File: `crates/forge-cli/src/commands/work/worker/errors.rs` and `ready.rs`
  - Mount Point / Shell: Governor Orchestration Loop
  - Route / Command: `forge work`
  - Call-Chain Trace: `crates/forge-cli/src/main.rs -> commands::work::orchestrator::run() -> dispatcher.rs -> ready.rs -> spawn_agent() -> error 429 -> errors::handle_transient_error() -> if all exhausted: shutdown without prompt else: invalidate & re-resolve -> render observable re-assignment`
  - Event / Trigger: Agent fails with HTTP 429 or ResourceExhausted

### 2.5 Hyrum's Law Awareness
- Non-interactive scripts and CI pipelines piping `forge status` will receive instant cached output without terminal escape codes or background task spawning.
- If `forge/_runtime/quota_cache.json` does not exist on disk (first run), the status command renders an initializing placeholder while kicking off discovery.

### 2.6 External Dependencies (RE-35)
- No new external dependencies required; utilizes standard library time and existing workspace crates (`tokio`, `console`, `serde`, `serde_json`).

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- Sub-Model Isolation: GIVEN `Gemini 4 Argon` is exhausted (0%) and `Gemini Models` has 50% remaining WHEN `is_model_exhausted` is evaluated for `gemini-3.8-flash-medium` THEN it returns false and does not trigger matrix staleness.
- Version-Safe Claude Isolation: GIVEN `claude-opus-5-5` is exhausted WHEN `claude-sonnet-5-5` or other versions are evaluated against version-specific categories THEN each version resolves to its exact matching tier.
- Reset Timestamp Elapse: GIVEN a quota category was marked exhausted with a reset timestamp at `T_reset` WHEN `now >= T_reset` THEN the cache is marked stale and triggers re-evaluation to restore adversarial pairing.
- Non-Interactive / Piped Status: GIVEN `forge status` is executed in a non-interactive shell or piped to a file WHEN executed THEN the command prints cached data immediately and does not emit escape sequences or background spinners.
- Reactive Work Prompt: GIVEN an agent hits rate limits during a pulse WHEN the Governor handles the error THEN `persona_matrix.json` is updated before the user continuation prompt appears.
- Global Quota Exhaustion: GIVEN all model quota categories are exhausted at 0% WHEN quota resolution is evaluated THEN the system bypasses LLM reclassification, invalidates the matrix, and halts `forge work` with an actionable reset message without prompting the human.

### 3.2 Provable Properties (Invariants)
- P-1 (Sub-Model Non-Contagion): Exhaustion of a specialized preview or sub-model tier (e.g. Argon) SHALL NOT cause the baseline model tier (e.g. Flash 3.8) to be evaluated as exhausted.
- P-2 (Status Non-Blocking Invariant): Cold `forge status` execution on an existing cache SHALL complete terminal rendering in less than 100 milliseconds regardless of external network latency.
- P-3 (Matrix Recalculation Idempotence): When multiple personas run concurrently or sequentially under exhausted quotas, re-evaluating the matrix against the same cache state SHALL produce deterministic model assignments.

## 4. SUCCESS CRITERIA
- `forge status` prints the status dashboard in under 50ms from cache.
- `is_model_exhausted` correctly discriminates between `gemini-4-argon` and `gemini-3.8` models with zero false positives.
- Reset timestamps correctly trigger proactive quota re-checks once elapsed.
- A 429 quota failure during `forge work` triggers immediate matrix recalculation and displays reassigned models upon next prompt.
- Full workspace test suite passes with zero regressions.

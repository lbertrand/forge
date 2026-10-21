# S0023: Asynchronous Model & Quota Lifecycle Engine

## 1. STATEMENT OF INTENT
- INTENT: Transition the Forge model and quota resolution subsystem into an asynchronous, cache-first lifecycle engine with reset-time awareness, non-blocking background refresh in `forge status`, version-safe category matching, and reactive pulse recovery during `forge work`.
- SCOPE: Covers `forge-core` pure model resolution, version-safe category matching, ISO/RFC-to-epoch reset time parsing, persistent `quota_cache.json`, non-blocking interactive background quota refresh in `forge status`, global exhaustion handling, and reactive matrix invalidation upon 429/quota errors in `forge work`.
- GOAL: Reduce `forge status` execution time from 20+ seconds to < 50ms, eliminate false-positive reclassifications caused by sub-model exhaustion (e.g. Gemini 4 Argon), proactively re-evaluate models when quota reset timestamps elapse, and ensure continuous pulse execution without manual matrix resets when quotas are exhausted during active work.
- CLOSED LOOP (RE-79): User executes command (`forge status` or `forge work`) -> system reads persistent `quota_cache.json` and `persona_matrix.json` -> if stale/expired, system asynchronously queries CLI provider (`/usage`, `models`) -> background task updates on-disk cache and matrix -> real-time observable feedback is rendered to the user terminal without blocking baseline inspection.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Core Capabilities
- Ubiquitous: The system SHALL read model quota status and persona model assignments from persistent cache files (`quota_cache.json` and `persona_matrix.json`) on disk prior to making any external CLI provider calls.
- Ubiquitous: The system SHALL perform version-aware and tier-aware model categorization, matching `gemini-4-argon*` specifically to Argon limit quotas, `gemini-3.8*` to general Gemini quotas, `claude-opus-5-5*` and `claude-sonnet-5-5*` specifically to Claude quotas, and `gpt-oss-120b*` specifically to GPT quotas.
- Ubiquitous: The system SHALL parse quota reset timestamps into Unix epoch seconds and track the earliest pending reset timestamp (`next_earliest_reset`).
- State-driven: WHILE the current timestamp is prior to `next_earliest_reset` and no quota error has been recorded, the system SHALL treat the cached quota information as fresh without issuing child process calls.
- Event-driven: WHEN an agent pulse in `forge work` fails with a quota or rate-limit error (HTTP 429 or ResourceExhausted), the system SHALL mark the failing model's category as exhausted in `quota_cache.json` and invalidate `persona_matrix.json`.
- Event-driven: WHEN `forge work` continues after a quota error, the system SHALL recalculate the persona matrix using available non-exhausted models and display the reassigned persona model to the user before prompting for continuation.
- Unwanted: IF an incoming model ID does not match the exact version tier of an exhausted quota category, the system SHALL NOT flag the model as exhausted.
- Unwanted: IF all model quota categories are exhausted (0% remaining across all available models), the system SHALL NOT attempt LLM matrix reclassification, SHALL invalidate the persona matrix, and SHALL halt pulse execution cleanly with an informative message indicating the earliest quota reset timestamp without prompting the user to respawn.

### 2.2 Operational Lifecycle (RE-80)
- Event-driven: WHEN `forge status` executes without an existing `quota_cache.json` on disk, the system SHALL initialize the cache and spawn the provider inquiry.
- Ubiquitous: The system SHALL provide persistent access via `forge status` to inspect current quota allocations, exhaustion statuses, and scheduled reset times.
- State-driven: WHILE operational, the system SHALL display the active persona-to-model assignments alongside adversarial pairing status in the status dashboard.
- State-driven: WHILE all available model quota categories are exhausted, the system SHALL display global capacity exhaustion and indicate the time remaining until the earliest quota reset.
- Unwanted: IF background quota resolution times out or fails, the system SHALL retain the last-known good cache and render a warning indicator with diagnostic guidance.

### 2.3 Observable Presentation & Four-State Surface (RE-79, RE-81)
- Ubiquitous: The system SHALL present model quota health and persona matrix allocations within the `forge status` dashboard and during `forge work` persona dispatch prompts.
- State-driven: WHILE no cache file exists on first run, the system SHALL display an empty/initializing quota state and trigger background discovery.
- State-driven: WHILE a background quota refresh executes on an interactive terminal, the system SHALL render a non-blocking background progress indicator (`⠋ Refreshing quota in background...`) without delaying facility dashboard output.
- Event-driven: WHEN background quota refresh completes, the system SHALL render the populated quota table and updated persona assignments in the terminal.
- Unwanted: IF a background refresh encounters an unrecoverable CLI error, the system SHALL render an actionable error notice while preserving existing facility metrics.
- Ubiquitous: The system SHALL render the interactive terminal layout adhering to the following wireframe reference:

```text
Forge Facility Status: Forge (v1.0.0)

Model Quota Usage: (cached 2m ago, next reset: 14m)
  • Gemini Models             | Weekly Limit Remaining    -> 23% remaining (resets: 2026-10-25T16:39:55Z)
  • Gemini Models             | Five Hour Limit Remaining -> 71% remaining (resets: 2026-10-21T13:26:33Z)
  • Claude and GPT models     | Weekly Limit Remaining    -> 0% (EXHAUSTED) (resets: 2026-10-26T21:16:55Z)
  • Gemini 4 Argon            | Argon Weekly Limit        -> 0% (EXHAUSTED) (resets: 2026-10-25T16:41:32Z)

Persona Model Matrix:
  • smith       -> gemini-3.8-flash-medium   (effort: medium)
  • inspector   -> gemini-3.8-flash-high     (effort: high  )
  • auditor     -> gemini-3.8-flash-high     (effort: high  )

[⠋ Refreshing live quota in background...]
```

### 2.4 End-to-End User Verification Walkthrough (RE-79, RE-80)
1. Step 1 (Cold Launch): User executes `forge status` on a repository with valid cache; the facility dashboard displays in under 50ms.
2. Step 2 (Background Refresh): If the cache is stale or reset time has passed, a non-blocking background indicator appears while the user reviews the dashboard.
3. Step 3 (Interactive Update): The background task completes within 4 seconds, replacing the indicator with updated quota statistics and writing the fresh cache to disk.
4. Step 4 (Execution & Failure Injection): User runs `forge work`; an agent pulse encounters a simulated 429 quota exhaustion on its assigned model.
5. Step 5 (Final Observation & Closed Loop): The Governor intercepts the error, marks the model exhausted, recalculates the persona matrix, displays the re-assignment notice to the terminal, and prompts the user `[Y/n]` to proceed with the fallback model. If all models are exhausted, it outputs the earliest reset timestamp and cleanly shuts down without prompting.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Sub-Model Quota Isolation: GIVEN `Gemini 4 Argon` is exhausted (0%) and `Gemini Models` has 50% remaining WHEN `is_model_exhausted` is evaluated for `gemini-3.8-flash-medium` THEN it returns false and does not trigger matrix staleness.
- Version-Safe Claude/GPT Isolation: GIVEN `claude-opus-5-5` is exhausted WHEN `claude-sonnet-5-5` or other versions are evaluated against version-specific categories THEN each version resolves to its exact matching tier.
- Reset Timestamp Elapse: GIVEN a quota category was marked exhausted with a reset timestamp at `T_reset` WHEN `now >= T_reset` THEN the cache is marked stale and triggers re-evaluation to restore adversarial pairing.
- Non-Interactive / Piped Status: GIVEN `forge status` is executed in a non-interactive shell or piped to a file WHEN executed THEN the command prints cached data immediately and does not emit escape sequences or background spinners.
- Reactive Work Prompt: GIVEN an agent hits rate limits during a pulse WHEN the Governor handles the error THEN `persona_matrix.json` is updated before the user continuation prompt appears.
- Global Quota Exhaustion: GIVEN all model quota categories are exhausted at 0% WHEN quota resolution is evaluated THEN the system bypasses LLM reclassification, invalidates the matrix, and halts `forge work` with an actionable reset message without prompting the human.

### 3.2 Provable Properties (Invariants)
- P-1 (Sub-Model Non-Contagion): Exhaustion of a specialized preview or sub-model tier (e.g. Argon) SHALL NOT cause the baseline model tier (e.g. Flash 3.8) to be evaluated as exhausted.
- P-2 (Status Non-Blocking Invariant): Cold `forge status` execution on an existing cache SHALL complete terminal rendering in less than 100 milliseconds regardless of external network latency.
- P-3 (Matrix Recalculation Idempotence): When multiple personas run concurrently or sequentially under exhausted quotas, re-evaluating the matrix against the same cache state SHALL produce deterministic model assignments.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Bypassing provider-enforced rate limits or rotating API keys across third-party accounts.
- Non-Goal: Hardcoding model pricing, context window limits, or vendor-specific token costs in the pure core.

### 4.2 Technical Constraints (RE-35)
- Dependencies: Standard library time utilities and existing workspace dependencies (`chrono` or standard `SystemTime`, `serde`, `serde_json`). No new unapproved external network crates.

### 4.3 Architectural Rationale
- Selected Approach: Cache-First asynchronous model lifecycle engine with reactive error invalidation.
- Alternatives Considered: Synchronous probe on every status run — Discarded due to severe 20+ second latency and user friction.
- Expected Consequences: Eliminates shell lag, guarantees instant CLI responsiveness, and ensures robust autonomous recovery when quota boundaries are crossed.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- `forge status` prints the status dashboard in under 50ms from cache.
- `is_model_exhausted` correctly discriminates between `gemini-4-argon` and `gemini-3.8` models with zero false positives.
- Reset timestamps correctly trigger proactive quota re-checks once elapsed.
- A 429 quota failure during `forge work` triggers immediate matrix recalculation and displays reassigned models upon next prompt.
- Full workspace test suite passes with zero regressions.

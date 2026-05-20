# S0017: Antigravity CLI Migration

## 1. Goal
Migrate the Forge execution engine from the retired Gemini CLI to the Antigravity CLI (`agy`).

## 2. Rationale (ADR)
The Gemini CLI is being retired and replaced by the Antigravity CLI (`agy`). This migration is necessary to maintain compatibility with the latest agent features, plugins, and the Antigravity 2.0 harness.

### 2.1 Alternatives Considered
- **Maintain Gemini CLI:** Rejected. The tool is deprecated and will eventually stop working with newer agent models and features.
- **Direct implementation of Agent Harness:** Rejected. Out of scope and would lose the benefits of the tested `agy` CLI.

### 2.2 Consequences
- Future agent updates will use the `ANTIGRAVITY_*` environment variable namespace.
- Some legacy `gemini` flags (like `-m`) are removed in favor of environment variables.
- The `FORGE_GEMINI_BINARY` environment variable will be superseded by `FORGE_AGY_BINARY`.

## 3. Requirements (EARS)
- RE-01: Ubiquitous: The facility SHALL use `agy` as the default agent execution engine.
- RE-02: Ubiquitous: The executor SHALL map `FORGE_MODEL` to `ANTIGRAVITY_MODEL` during agent startup.
- RE-03: Ubiquitous: The executor SHALL use the `--dangerously-skip-permissions` flag to ensure non-interactive operation during task execution.
- RE-04: Ubiquitous: The executor SHALL use the `--print` flag to pass the generated prompt to the agent.
- RE-05: Ubiquitous: The system SHALL support overriding the CLI binary path via the `FORGE_AGY_BINARY` environment variable.

## 4. Edge Case Catalog (BDD)

### 4.1 Scenario: Environment Variable Inheritance
- **GIVEN** `FORGE_MODEL` is set to `gemini-2.0-flash-exp`
- **WHEN** `RealExecutor` starts an agent
- **THEN** The sub-process environment MUST contain `ANTIGRAVITY_MODEL=gemini-2.0-flash-exp`

### 4.2 Scenario: Binary Overriding
- **GIVEN** `FORGE_AGY_BINARY` is set to `/usr/local/bin/agy-custom`
- **WHEN** `RealExecutor` starts an agent
- **THEN** The sub-process MUST be spawned using `/usr/local/bin/agy-custom`

### 4.3 Scenario: Permission Bypass
- **GIVEN** A task is being executed non-interactively
- **WHEN** The agent is spawned
- **THEN** The command MUST include `--dangerously-skip-permissions` to prevent permission prompts.

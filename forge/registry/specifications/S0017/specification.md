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

## 3. REQUIREMENTS (EARS)
- RE-01: Ubiquitous: The facility SHALL prioritize `agy` as the agent execution engine, falling back to `gemini` if `agy` is not discovered in the environment.
- RE-02: Ubiquitous: The executor SHALL map `FORGE_MODEL` to both `ANTIGRAVITY_MODEL` and `GEMINI_MODEL` during agent startup to ensure compatibility across CLI versions.
- RE-03: Ubiquitous: The executor SHALL use the `--dangerously-skip-permissions` flag (for `agy`) or `--skip-trust` (for `gemini`) to ensure non-interactive operation during task execution.
- RE-04: Ubiquitous: The executor SHALL use the `--print` flag to pass the generated prompt to the agent.
- RE-05: Ubiquitous: The system SHALL support overriding the CLI binary path via `FORGE_AGY_BINARY` (primary) or `FORGE_GEMINI_BINARY` (fallback).
- RE-06: Ubiquitous: The system SHALL verify the presence of at least one valid agent CLI during environment verification (`forge init`).

## 4. EDGE CASE CATALOG (BDD)

### 4.1 Scenario: Dynamic Discovery (Migration Bridge)
- **GIVEN** `agy` is installed and `gemini` is installed
- **WHEN** `RealExecutor` starts an agent
- **THEN** The system MUST prioritize `agy`.

### 4.2 Scenario: Graceful Fallback
- **GIVEN** `agy` is missing from the environment
- **WHEN** `RealExecutor` starts an agent
- **THEN** The system MUST fallback to `gemini` and emit a deprecation warning to the facility log.


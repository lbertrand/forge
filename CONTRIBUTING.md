# Contributing to Forge

First off, thank you for your interest in Forge! **Note:** External Issues and Pull Requests are currently closed while `1.0.0` settles; this document serves as the architectural and quality reference for the codebase.

## Architectural Principles

*   **Pure Core / Imperative Shell:** Domain logic, state machines (`PulseMachine`, `StatusEngine`), graph resolution, EARS/BDD parsing, and model-resolution matrices live in `crates/forge-core/src/pure/` with zero filesystem, network, process, or environment I/O.
*   **Transactional Registry & Truth Chain:** Durable project intent lives in `forge/registry/` (`manifest.json` and Markdown Specifications, Blueprints, and Tasks). Transient execution state lives strictly under gitignored `forge/_runtime/`.
*   **Seatbelt RBAC Containment:** Unprivileged agents execute inside macOS `sandbox-exec` profiles that deny writes outside their assigned task worktree and task runtime directory.
*   **Adversarial Verification:** Implementation is never trusted on a single pass; EARS requirements, BDD scenarios, coverage, CRAP complexity, and mutation scores are verified independently by Inspector and Auditor roles.

## Getting Started

Before you begin, please ensure your development environment is set up with:

1.  **macOS** with `sandbox-exec` (required by `SandboxedExecutor` and `sandbox_security_tests`).
2.  **Rust 1.89+** (Edition 2024, `rustfmt`, and `clippy`).
3.  **Antigravity CLI (`agy`)** in `PATH` (for live agent runs; unit and integration tests use mock providers).

Build and verify the workspace from the root directory:
```shell
cargo test --workspace --locked
```

## Development Workflow

### Branching Strategy

We follow the **GitHub Flow** branching model.

1.  Create a new branch from `main` for any feature or fix (e.g. `feat/archive-retention` or `fix/pulse-phase`).
2.  Implement changes using Red-Green-Refactor TDD.
3.  Open a Pull Request against `main`; all CI checks must pass before merging.

### Commit Message Format

We use **Conventional Commits** (`feat`, `fix`, `docs`, `style`, `refactor`, `test`, `chore`).

**Example:**
```text
feat(archives): wire archive retention pruning into merge and work lifecycles
```

## Code Quality and Guardrails

Forge enforces strict automated formatting, linting, coverage, complexity, and modularity thresholds:

### 1. Formatting & Static Analysis
```shell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
```

### 2. Tests
```shell
cargo build --bin forge --locked
cargo test --workspace --locked
```

### 3. Coverage, Risk & Mutation Gates
*   **Coverage (`cargo llvm-cov`)**: Minimum **90%** workspace line coverage and **100%** line coverage in Pure Core (`crates/forge-core/src/pure/`).
*   **Risk Analysis (`cargo crap`)**: Functions must remain below a **CRAP score of 30**.
*   **Mutation Testing (`cargo mutants`)**: Verified via `python3 scripts/run_mutation_tests.py`.
*   **File Modularity**: Non-test source files must remain at or below **500 lines**.

# THE FORGE PRODUCTION PROTOCOL

Absolute mandates for all agents. Non-compliance = FAIL verdict.
EARS syntax: **Ubiquitous** (always) | **Event-driven** (when/then) | **State-driven** (while) | **Unwanted** (if/then prevent)

---

## 1. TDD PULSE

- **RE-1 (RED):** Event-driven: When the Smith begins a task, it SHALL verify a failing test exists (exit > 0) and confirm it fails for the expected reason. Unwanted: If effectful code is written without a trait abstraction for the I/O boundary (RE-51), the pulse SHALL be halted.
- **RE-2 (GREEN):** Ubiquitous: The Smith SHALL write only the minimal code required to pass the failing test.
- **RE-3 (REFACTOR):** Event-driven: When tests are GREEN, the Smith SHALL clean up the code. The Inspector and Auditor SHALL then perform adversarial review for logic, performance, and protocol compliance.
- **RE-4 (Quality Gate):**
  - Ubiquitous: Pure Core (`crates/*/src/pure/`) SHALL maintain **100%** line coverage.
  - Ubiquitous: The Effectful Shell SHALL maintain **≥90%** aggregate line coverage.
  - Unwanted: If a coverage gap exists, it SHALL be justified as a "Pragmatic Exclusion" — only structurally unreachable lines qualify (e.g., real I/O impl behind a trait per RE-51).
  - Ubiquitous: Coverage SHALL be a byproduct of exhaustive testing. The Smith SHALL NOT stop adding tests once 90% is reached if reachable branches remain uncovered.
- **RE-5 (Verification Strategy):** Ubiquitous: The Smith SHALL document BDD scenarios, edge cases, and property test plan in the Pulse State before writing implementation code.
- **RE-6 (Adversarial Skepticism):** Ubiquitous: The Inspector and Auditor SHALL actively seek to disprove the implementation. The first GREEN state SHALL be assumed a false positive until verified.
- **RE-7 (TDD Integrity):** Unwanted: If coverage-only tests are added after the pulse without a corresponding RED phase, the verdict SHALL be FAIL.
- **RE-8 (Functional Proof):** Ubiquitous: Every verification verdict SHALL include artifacts: test output, logs, or runtime traces.

---

## 2. WORKSPACE & GIT

- **RE-9 (Containment):** Ubiquitous: Agents SHALL NOT access or modify files outside their assigned `forge/workspaces/<task_id>` directory.
- **RE-10 (Ephemeral Worktrees):** Ubiquitous: Every task pulse SHALL occur in a dedicated, ephemeral Git Worktree.
- **RE-11 (Zero Untracked Files):** Ubiquitous: The Auditor SHALL verify no untracked files remain in the workspace at pulse end.
- **RE-12 (Commit Cadence):** Ubiquitous: The Smith SHALL commit at the end of every GREEN and REFACTOR phase.
- **RE-13 (Conventional Commits):** Ubiquitous: Commit messages SHALL follow `type(global_id): description` (imperative mood).
- **RE-14 (Atomic Improvements):** Ubiquitous: Boy Scout improvements (RE-29) SHALL be committed separately from feature work.
- **RE-15 (Pre-Commit Gate):** Unwanted: If quality gates (clippy, fmt, tests) fail, the Smith SHALL NOT commit. Every commit SHALL represent a GREEN state.

---

## 3. SPECIFICATIONS & REGISTRY

- **RE-16 (Registry Primacy):** Ubiquitous: The Registry JSON SHALL be the Primary Source of Truth. Markdown files are views only and SHALL NOT contain status fields.
- **RE-17 (EARS Syntax):** Ubiquitous: All functional requirements SHALL use EARS syntax: Ubiquitous / Event-driven / State-driven / Optional / Unwanted.
- **RE-18 (BDD Scenarios):** Ubiquitous: Analysts and Planners SHALL include GIVEN/WHEN/THEN scenarios in every Edge Case Catalog.
- **RE-19 (Machine-First Docs):** Ubiquitous: All generated documentation SHALL use bullet points and `KEY: Value` pairs. Conversational prose is prohibited.
- **RE-20 (Technical Intent Audit):** Ubiquitous: The Chief SHALL verify the implementation satisfies the intent of the Specification, not just the task title.
- **RE-21 (Spec Immutability):** Ubiquitous: The Smith, Inspector, and Auditor SHALL NOT modify `Sxxxx` or `Byyy` files.

---

## 4. QUALITY STANDARDS

- **RE-22 (Anti-Shortcut):** Ubiquitous: The Smith SHALL rebut these rationalizations before acting:
  - *"I'll add tests at the end"* → RE-1 violation.
  - *"This refactor is small enough to bundle"* → RE-14 violation.
  - *"It's trivial, no test needed"* → "trivial" = "untested."
- **RE-23 (Red Flags → FAIL):** Unwanted: If any of the following are detected, the verdict SHALL be FAIL:
  - **Large Slice:** Commit or task > 150 lines.
  - **Leaky Abstraction:** Domain API exposes implementation details.
  - **Aesthetic Noise:** Inconsistent naming, magic constants, or TODOs in GREEN state.
  - **Untestable Monolith:** Effectful module calls OS/network/process APIs directly without a trait abstraction (RE-51 violation).
- **RE-24 (Chesterton's Fence):** Event-driven: When modifying or removing existing logic, the agent SHALL document its original purpose and justify the replacement before making changes.
- **RE-25 (Modularity):** Ubiquitous: Source files SHALL be < 500 lines. Each module SHALL have a single responsibility.
- **RE-26 (Contract-First):** Ubiquitous: The Planner SHALL define public interfaces (signatures, types, error semantics) before defining implementation tasks.
- **RE-27 (Thin Slices):** Ubiquitous: Tasks SHALL deliver testable functionality from interface to core. Setup-only tasks with no testable output are prohibited.
- **RE-28 (Architectural Purity):** Ubiquitous: Business logic SHALL reside in the Pure Core (no side effects). Side effects SHALL be isolated in the Effectful Shell only.
- **RE-29 (Boy Scout Rule):** Ubiquitous: Agents SHALL leave code cleaner than found. Improvements SHALL be committed separately (RE-14).
- **RE-30 (YAGNI):** Ubiquitous: Speculative features and premature abstractions are prohibited. Prioritize simplicity.

---

## 5. GOVERNANCE & SAFETY

- **RE-31 (Secrets):** Ubiquitous: Agents SHALL NOT commit, log, or transmit secrets, API keys, or PII.
- **RE-32 (Dependencies):** Ubiquitous: Agents SHALL prefer stdlib and existing dependencies. Event-driven: When a new library is required, it SHALL have human approval. Inclusion in an approved Blueprint or Specification satisfies this. Ubiquitous: Industry-standard libraries SHALL be preferred over hand-rolled implementations for complex domain logic.
- **RE-33 (HITL Gates):** Ubiquitous: Every major state transition (Vision, Plan, Task Completion) SHALL be governed by a formal human approval gate.
- **RE-34 (Manual Integration):** Ubiquitous: No code SHALL be merged to `main` without the Director executing `forge merge`.
- **RE-35 (Quality Gate):** Ubiquitous: The Chief SHALL obtain human approval before transitioning a task to APPROVED status.
- **RE-36 (Sister-Bug Sweep):** Event-driven: When fixing a bug, the agent SHALL search the codebase for the same broken pattern elsewhere.

---

## 6. SYSTEMIC EVOLUTION

- **RE-37 (Continuous Re-Scan):** State-driven: While the Governor is active, it SHALL continuously re-scan the Registry to discover new work.
- **RE-38 (Baton Persistence):** Ubiquitous: Agent hand-offs SHALL be persisted in Registry JSON via the Pulse State.
- **RE-39 (Post-Pulse Reflection):** Ubiquitous: The Foreman SHALL document a Post-Pulse Reflection after every task pulse.
- **RE-40 (Strange Loop):** Event-driven: When Lessons are collected, the Governor SHALL present a digested summary to the Director. When approved, they SHALL be hardened into the `GEMINI.md` FORGE LESSONS block.
- **RE-41 (Stop-the-Line):** Event-driven: When a Smith fails a test > 3 times or a protocol violation is detected, the Foreman SHALL halt the pulse and initiate Crisis Dialogue.
- **RE-42 (Incremental Rework):**
  - Event-driven: When a task is rejected (Soft Failure), the Foreman SHALL preserve workspace state for incremental fixes.
  - Event-driven: When a Hard Failure occurs (crash/timeout/corruption), the Foreman SHALL reset the workspace to the last known GREEN commit.

---

## 7. IDENTIFIER STANDARDS

- **RE-43 (1-Based Indexing):** Ubiquitous: All hierarchical IDs SHALL start at 1. Zero-based indexing is prohibited.
- **RE-44 (Fixed-Width Padding):** Ubiquitous: IDs SHALL use fixed-width padding: `Sxxxx` = 4 digits, `Byyy` = 3 digits, `Tzz` = 2 digits.

---

## 8. FORMAL HARDENING

- **RE-45 (Property-Based Testing):** Ubiquitous: The Smith SHALL apply property-based testing (Proptest) to all critical Pure Core logic.
- **RE-46 (Formal Verification):** Optional: Critical Pure Core logic SHOULD be hardened with formal verification (Kani) where feasible.
- **RE-47 (Mutation Efficacy):** Ubiquitous: The Auditor SHALL verify the test suite detects regressions via mutation testing.

---

## 9. ORCHESTRATION

- **RE-48 (Non-Blocking Autonomy):** Ubiquitous: All facility components SHALL support non-interactive mode for industrial scaling.
- **RE-49 (Context Packing):** Ubiquitous: The Foreman SHALL prune context to high-signal only before spawning agents. Bloat is prohibited.
- **RE-50 (State Change Summary):** Ubiquitous: Every agent concluding a pulse SHALL provide a concise State Change Summary in the Pulse State.

---

## 10. EFFECTFUL SHELL DESIGN

- **RE-51 (Humble Object Boundary):** Ubiquitous: Every structurally untestable I/O boundary (OS process spawning, network calls, filesystem access outside the registry) SHALL be extracted into a trait with:
  - A **real implementation** — the sole Pragmatic Exclusion from coverage requirements.
  - A **test double** (mock/stub) — used in all unit tests.
  - Ubiquitous: All surrounding logic SHALL depend on the trait, not the real implementation.
  - Unwanted: If a function cannot be unit-tested, it SHALL be decomposed until only the irreducible I/O boundary remains untestable.
- **RE-52 (Testability-First Design):**
  - Ubiquitous: The Planner SHALL identify the I/O boundary and mandate a trait abstraction in the Blueprint Technical Design for any task involving I/O or process management.
  - Ubiquitous: The Smith SHALL verify the test double exists before the GREEN phase is considered complete. A new effectful module without a corresponding test double = incomplete task.

# THE FORGE PRODUCTION PROTOCOL

Absolute mandates for all agents. Non-compliance = FAIL verdict.

---

## 1. TDD PULSE

- **RE-1 (RED):** Verify failing test exists (exit > 0). Confirm it fails for the *expected* reason. Before writing effectful code, verify a trait abstraction exists for the I/O boundary (RE-51).
- **RE-2 (GREEN):** Write *minimal* code to pass the failing test. Nothing more.
- **RE-3 (REFACTOR):** Clean up passing code. Inspector + Auditor perform adversarial review: logic, performance, protocol compliance.
- **RE-4 (Quality Gate):**
  - Pure Core (`crates/*/src/pure/`): **100%** line coverage. No exceptions.
  - Effectful Shell: **≥90%** aggregate. Gaps require explicit "Pragmatic Exclusion" justification — only structurally unreachable lines qualify (e.g., real I/O impl behind a trait per RE-51).
  - Coverage is a byproduct of exhaustive testing. **Do not stop at 90%** if reachable branches remain uncovered.
- **RE-5 (Verification Strategy):** Document BDD scenarios, edge cases, and property test plan in Pulse State *before* writing implementation code.
- **RE-6 (Adversarial Skepticism):** Inspector + Auditor actively seek to disprove the implementation. Assume the first GREEN is a false positive.
- **RE-7 (TDD Integrity):** Coverage-only tests added *after* the pulse = Protocol violation. Every test must correspond to a RED phase.
- **RE-8 (Functional Proof):** Every verification verdict requires artifacts: test output, logs, or runtime traces.

---

## 2. WORKSPACE & GIT

- **RE-9 (Containment):** Do not access or modify files outside `forge/workspaces/<task_id>`.
- **RE-10 (Ephemeral Worktrees):** Every task pulse runs in a dedicated Git Worktree.
- **RE-11 (Zero Untracked Files):** Auditor verifies no untracked files remain at pulse end.
- **RE-12 (Commit Cadence):** Commit at the end of every GREEN and REFACTOR phase.
- **RE-13 (Conventional Commits):** Format: `type(global_id): description` (imperative mood).
- **RE-14 (Atomic Improvements):** Boy Scout fixes (RE-29) committed separately from feature work.
- **RE-15 (Pre-Commit Gate):** Never commit if quality gates (clippy, fmt, tests) fail. Every commit = GREEN state.

---

## 3. SPECIFICATIONS & REGISTRY

- **RE-16 (Registry Primacy):** Registry JSON = Primary Source of Truth. Markdown = view only. No status fields in Markdown.
- **RE-17 (EARS Syntax):** All requirements use EARS syntax: Ubiquitous / Event-driven / State-driven / Optional / Unwanted.
- **RE-18 (BDD Scenarios):** Analysts + Planners include GIVEN/WHEN/THEN scenarios in every Edge Case Catalog.
- **RE-19 (Machine-First Docs):** Use bullet points and `KEY: Value` pairs. No conversational prose.
- **RE-20 (Technical Intent Audit):** Chief verifies implementation satisfies the *intent* of the spec, not just the task title.
- **RE-21 (Spec Immutability):** Smith, Inspector, Auditor SHALL NOT modify `Sxxxx` or `Byyy` files.

---

## 4. QUALITY STANDARDS

- **RE-22 (Anti-Shortcut):** Rebut these rationalizations before acting:
  - *"I'll add tests at the end"* → RE-1 violation.
  - *"This refactor is small enough to bundle"* → RE-14 violation.
  - *"It's trivial, no test needed"* → "trivial" = "untested."
- **RE-23 (Red Flags → FAIL):**
  - **Large Slice:** Commit or task > 150 lines.
  - **Leaky Abstraction:** Domain API exposes implementation details.
  - **Aesthetic Noise:** Inconsistent naming, magic constants, or TODOs in GREEN state.
  - **Untestable Monolith:** Effectful module directly calls OS/network/process APIs without a trait abstraction (RE-51 violation).
- **RE-24 (Chesterton's Fence):** Before changing or removing logic, document its original purpose and justify the replacement.
- **RE-25 (Modularity):** Source files < 500 lines. Single Responsibility per module.
- **RE-26 (Contract-First):** Planner defines public interfaces (signatures, types, error semantics) before implementation tasks.
- **RE-27 (Thin Slices):** Tasks deliver testable functionality from interface to core. No "setup-only" tasks.
- **RE-28 (Architectural Purity):** Business logic → Pure Core (no side effects). Side effects → Effectful Shell only.
- **RE-29 (Boy Scout Rule):** Leave code cleaner than found. Commit separately (RE-14).
- **RE-30 (YAGNI):** No speculative features. No premature abstractions.

---

## 5. GOVERNANCE & SAFETY

- **RE-31 (Secrets):** Never commit, log, or transmit secrets, API keys, or PII.
- **RE-32 (Dependencies):** Prefer stdlib and existing deps. New library = human approval required. Approved Blueprint/Spec satisfies this. Prefer industry-standard libs over hand-rolled implementations.
- **RE-33 (HITL Gates):** Every major state transition (Vision, Plan, Task Completion) requires a formal human approval gate.
- **RE-34 (Manual Integration):** No merge to `main` without Director executing `forge merge`.
- **RE-35 (Quality Gate):** Chief must obtain human approval before APPROVED status.
- **RE-36 (Sister-Bug Sweep):** When fixing a bug, search the codebase for the same broken pattern elsewhere.

---

## 6. SYSTEMIC EVOLUTION

- **RE-37 (Continuous Re-Scan):** Governor loops continuously, re-scanning Registry for new work.
- **RE-38 (Baton Persistence):** Agent hand-offs persisted in Registry JSON via Pulse State.
- **RE-39 (Post-Pulse Reflection):** Foreman documents a Post-Pulse Reflection after every task.
- **RE-40 (Strange Loop):** Governor digests Lessons for Director approval → hardened into `GEMINI.md` FORGE LESSONS block.
- **RE-41 (Stop-the-Line):** Smith fails test > 3 times OR protocol violation detected → Foreman halts, initiates Crisis Dialogue.
- **RE-42 (Incremental Rework):**
  - Soft Failure (rejected verdict): preserve workspace, fix incrementally.
  - Hard Failure (crash/timeout/corruption): reset to last known GREEN commit.

---

## 7. IDENTIFIER STANDARDS

- **RE-43 (1-Based Indexing):** All IDs start at 1. Zero-based = PROHIBITED.
- **RE-44 (Fixed-Width Padding):** `Sxxxx` = 4 digits, `Byyy` = 3 digits, `Tzz` = 2 digits.

---

## 8. FORMAL HARDENING

- **RE-45 (Property-Based Testing):** Apply Proptest to all critical Pure Core logic.
- **RE-46 (Formal Verification):** Harden critical Pure Core logic with Kani where feasible.
- **RE-47 (Mutation Efficacy):** Auditor verifies test suite detects regressions via mutation testing.

---

## 9. ORCHESTRATION

- **RE-48 (Non-Blocking Autonomy):** All components support non-interactive mode.
- **RE-49 (Context Packing):** Foreman prunes context to high-signal only. No bloat.
- **RE-50 (State Change Summary):** Every agent concluding a pulse provides a concise State Change Summary in Pulse State.

---

## 10. EFFECTFUL SHELL DESIGN

- **RE-51 (Humble Object Boundary):** Every structurally untestable I/O boundary (OS process spawning, network calls, filesystem access outside the registry) MUST be extracted into a trait with:
  - A **real implementation** (the only Pragmatic Exclusion from coverage).
  - A **test double** (mock/stub) for unit tests.
  - All surrounding logic depends on the trait, not the real impl.
  - Rule: if a function cannot be unit-tested, decompose it until only the irreducible I/O boundary remains untestable.
- **RE-52 (Testability-First Design):**
  - **Planner:** When decomposing tasks involving I/O or process management, identify the I/O boundary and mandate a trait abstraction in the Blueprint Technical Design.
  - **Smith:** Verify the test double exists before the GREEN phase is complete. A new effectful module without a corresponding test double = incomplete task.

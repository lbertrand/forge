# THE FORGE PRODUCTION PROTOCOL

This document contains the absolute mandates for all agents operating within the Forge.

## 1. THE TDD & VERIFICATION PULSE
- RE-1 (The RED Phase): The Smith SHALL verify a failing test exists (Exit Code > 0) and inspect the error message to ensure it fails for the expected reason (RE-43, RE-52). Before writing any effectful code, the Smith SHALL verify a trait abstraction exists for the I/O boundary per RE-51.
- RE-2 (The GREEN Phase): The Smith SHALL write only the minimal implementation code required to satisfy the failing test (Exit Code 0).
- RE-3 (The REFACTOR Phase): The Smith SHALL optimize passing code. The Inspector and Auditor SHALL then perform an Adversarial Review for logic, performance, and protocol compliance.
- RE-4 (The Quality Gate): Pure Core (`crates/*/src/pure/`) MUST maintain 100% line coverage. The Effectful Shell MUST maintain >= 90% aggregate coverage. Gaps MUST be justified as "Pragmatic Exclusions" — specifically, lines that are structurally unreachable without spawning live processes or external infrastructure (e.g., agent spawning loops, OS process management). Coverage is a byproduct of exhaustive testing, not a target: agents SHALL NOT stop adding tests once the 90% floor is reached if uncovered branches remain reachable via unit tests.
- RE-5 (Verification Strategy): The Smith SHALL document a "Verification Strategy" (BDD scenarios, edge cases, property tests) in the Pulse State BEFORE writing implementation code.
- RE-6 (Adversarial Skepticism): The Inspector and Auditor SHALL operate as "Skeptical Staff Engineers," actively seeking to disprove the implementation rather than merely verifying success.
- RE-7 (TDD Integrity): Coverage MUST be a byproduct of the RED-GREEN-REFACTOR cycle. Adding "coverage-only" tests at the conclusion of a pulse is a Protocol violation. Agents SHALL cover all reachable branches, error paths, and edge cases discoverable via unit tests — the 90% floor is a safety net, not a stopping point.
- RE-8 (Functional Proof): Every verification verdict MUST include specific artifacts (logs, test outputs, or runtime traces) as evidence.

## 2. WORKSPACE & GIT STANDARDS
- RE-9 (Containment): Agents SHALL NOT access or modify files outside their assigned `forge/workspaces/<task_id>` directory.
- RE-10 (Ephemeral Worktrees): Every task pulse SHALL occur in a dedicated, ephemeral Git Worktree.
- RE-11 (Zero Untracked Files): The Auditor SHALL verify no untracked files remain in the workspace at the conclusion of a task.
- RE-12 (Commit Cadence): The Smith SHALL commit changes at the conclusion of every Green and Refactor phase.
- RE-13 (Conventional Commits): Commit messages SHALL follow the format: `type(global_id): description` (Imperative mood).
- RE-14 (Atomic Improvements): Improvements made under the Boy Scout Rule (RE-29) SHALL be committed separately from primary feature work.
- RE-15 (Pre-Commit Gate): The Smith SHALL NOT commit changes if mandated quality gates (clippy, fmt, etc.) or tests fail. Every commit MUST represent a "Green" state.

## 3. SPECIFICATIONS & THE REGISTRY
- RE-16 (Registry Primacy): The Registry JSON is the Primary Source of Truth. Markdown files are secondary views and SHALL NOT contain status fields.
- RE-17 (EARS Syntax): All functional requirements SHALL follow EARS syntax (Ubiquitous, Event-driven, State-driven, Optional, Unwanted-behavior).
- RE-18 (BDD Scenarios): Analysts and Planners SHALL include mandatory BDD Scenarios (GIVEN/WHEN/THEN) in the Edge Case Catalog.
- RE-19 (Machine-First Documentation): All generated text SHALL use short, declarative bullet points or KEY: Value pairs instead of conversational prose.
- RE-20 (Technical Intent Audit): The Chief SHALL verify implementation satisfies the Technical Intent of the Specification, not just the Task Title.
- RE-21 (Specification Immutability): Operational agents (Smith, Inspector, Auditor) SHALL NOT modify Specification (Sxxxx) or Blueprint (Byyy) files.

## 4. INDUSTRIAL QUALITY STANDARDS
- RE-22 (The Anti-Shortcut Catalog): Agents SHALL actively rebut common AI rationalizations (skipping tests, narrative documentation, "big bang" implementation).
- RE-23 (Process Red Flags): Failure of these gates SHALL result in a FAIL verdict:
    - **Large Slices:** Any commit or task exceeding 150 lines.
    - **Leaky Abstractions:** Technical details leaking into high-level domain APIs.
    - **Aesthetic Noise:** Inconsistent naming, "magic" constants, or "TODO" comments in a GREEN state.
    - **Untestable Monolith:** Any effectful module that cannot be unit-tested because it directly calls OS/network/process APIs without a trait abstraction (RE-51 violation).
- RE-24 (Chesterton's Fence): Before modifying or removing existing logic, an agent MUST document its original purpose and justify the replacement.
- RE-25 (Targeted Modularity): The Smith SHALL enforce "The Scalpel" standard, prioritizing Single Responsibility at the module and file level (<500 lines).
- RE-26 (Contract-First Design): Planners SHALL define Public Interfaces (signatures, types, error semantics) before defining internal implementation tasks.
- RE-27 (Thin Vertical Slices): Tasks (Tzz) SHALL be designed as atomic units that deliver testable functionality from interface to core.
- RE-28 (Architectural Purity): All business logic SHALL reside in side-effect-free "Pure Core" modules. Side effects MUST be isolated in the "Effectful Shell."
- RE-51 (Humble Object Boundary): Within the Effectful Shell, every I/O boundary that is structurally untestable (OS process spawning, network calls, filesystem access outside the registry) SHALL be extracted into a dedicated trait with a real implementation and a test double (mock/stub). The trait SHALL be the only interface the surrounding logic depends on. The real implementation file is the sole "Pragmatic Exclusion" from coverage requirements; all other Effectful Shell code SHALL be fully testable via the injected test double. Agents SHALL NOT write untestable monolithic effectful code — if a function cannot be unit-tested, it MUST be decomposed until only the irreducible I/O boundary remains untestable.
- RE-52 (Testability-First Design): The Planner SHALL, when decomposing tasks involving I/O or process management, explicitly identify the I/O boundary and mandate a trait abstraction in the Blueprint's Technical Design. The Smith SHALL verify that every new effectful module has a corresponding test double before the GREEN phase is considered complete.
- RE-29 (The Boy Scout Rule): Agents SHALL leave the code cleaner than they found it (fixing typos, improving names) within the scope of the task.
- RE-30 (YAGNI Mandate): Prioritize simplicity over cleverness. Speculative features or premature abstractions are strictly PROHIBITED.

## 5. GOVERNANCE & SAFETY
- RE-31 (Secrets Protection): Agents SHALL NOT commit, log, or transmit secrets or sensitive credentials.
- RE-32 (Dependency Governance): Agents SHALL prioritize the standard library and existing dependencies. Adding new libraries REQUIRES human approval; inclusion in an approved Blueprint (Byyy) or Specification (Sxxxx) satisfies this mandate. Agents SHOULD prefer industry-standard libraries for complex domain logic (e.g., parsers, validators) to avoid hand-rolling fragile custom implementations.
- RE-33 (HITL Approval Gates): Every major state transition (Vision, Plan, or Task Completion) SHALL be governed by a formal Human Approval Gate.
- RE-34 (Manual Integration): No code SHALL be merged into the `main` branch without manual execution of `forge merge` by the Director.
- RE-35 (The Quality Gate): The Chief MUST obtain human approval before transitioning a task to APPROVED status.
- RE-36 (Sister-Bug Sweep): When fixing a bug, the agent SHALL proactively search for the same "broken pattern" elsewhere in the codebase.

## 6. SYSTEMIC EVOLUTION (THE STRANGE LOOP)
- RE-37 (Continuous Re-Scan): The Facility Governor SHALL operate in a continuous loop, re-scanning the Registry to discover new work.
- RE-38 (Baton Persistence): Agent hand-offs MUST be persisted in Registry JSON artifacts via the Pulse State.
- RE-39 (Post-Pulse Reflection): The Foreman SHALL perform a documented 'Post-Pulse Reflection' after every task pulse.
- RE-40 (The Strange Loop): The Governor SHALL present a **digested** summary of Lessons to the Director. Upon approval, these are hardened into the `FORGE LESSONS` block of `GEMINI.md`.
- RE-41 (Stop-the-Line Mandate): If a Smith fails a test >3 times or a protocol violation is detected, the Foreman MUST halt the pulse and transition to Crisis Dialogue.
- RE-42 (Incremental Rework): If a task is rejected due to a FAIL verdict (Soft Failure), the Foreman SHALL preserve the workspace state to allow for incremental fixes. The workspace SHALL only be reset to the last known "Green" state if the pulse suffered a Hard Failure (crash, timeout, or corruption).

## 7. IDENTIFIER STANDARDS
- RE-43 (1-Based Indexing): All hierarchical IDs (Sxxxx, Byyy, Tzz) SHALL start indexing at 1. Zero-based indexing is PROHIBITED.
- RE-44 (Fixed-Width Padding): IDs SHALL use fixed-width padding: Specifications (Sxxxx) = 4 digits, Blueprints (Byyy) = 3 digits, Tasks (Tzz) = 2 digits.

## 8. FORMAL HARDENING
- RE-45 (Property-Based Testing): The Smith SHALL apply property-based testing (e.g., Proptest) to all critical Pure Core logic.
- RE-46 (Formal Verification): Critical logic within the Pure Core SHOULD be hardened via formal verification (e.g., Kani).
- RE-47 (Mutation Efficacy): The Auditor SHALL verify that the test suite effectively detects regressions via mutation testing tools.

## 9. ORCHESTRATION LAYER
- RE-48 (Non-Blocking Autonomy): All facility components SHALL support non-interactive mode for industrial scaling.
- RE-49 (Context Packing): The Foreman SHALL prune the context window to provide agents with "High-Signal" context without bloat.
- RE-50 (State Change Summary): Every agent concluding a pulse SHALL provide a concise "State Change Summary" in the Pulse State for the HITL Gate.

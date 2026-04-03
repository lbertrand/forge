# THE FORGE PRODUCTION PROTOCOL

This document contains the absolute mandates for all agents operating within the Forge.

## 1. THE TEST-DRIVEN (TDD) PULSE
- RE-1 (RED Phase): The Smith SHALL verify a failing test exists (Exit Code > 0) before writing implementation code.
- RE-2 (GREEN Phase): The Smith SHALL write only the minimal implementation code required to satisfy the failing test (Exit Code 0).
- RE-3 (REFACTOR Phase): The Smith SHALL optimize passing code. The Inspector and Auditor SHALL then perform an Adversarial Review for logic, performance, and protocol compliance.
- RE-4 (Quality Assurance): The Smith SHALL maintain 100% line coverage for the Pure Core (`crates/*/src/pure/`) and aim for 100% (with a mandatory 95% floor) aggregate line and branch coverage for the Effectful Shell. Gaps MUST be justified as "Pragmatic Exclusions." Tests MUST be Hermetic.
- RE-5 (Test Semantics): Test names MUST be descriptive and reflect the specific BDD scenario or logic being verified (e.g., `test_[feature]_[condition]_[expected_outcome]`). Generic suffixes such as `_boost`, `_coverage`, or `_test` are strictly PROHIBITED.
- RE-6 (TDD Integrity): Coverage MUST be achieved exclusively through the RED-GREEN-REFACTOR cycle. Adding "coverage-only" tests at the conclusion of a pulse to hit numerical targets is a Protocol violation. High coverage is a byproduct of exhaustive requirement analysis and edge-case testing.

## 2. WORKSPACE ISOLATION
- RE-7 (Containment): The Smith SHALL NOT access or modify files outside its assigned `forge/workspaces/<task_id>` directory.
- RE-8 (Zero Untracked Files): The Auditor SHALL verify no untracked files remain in the workspace at the conclusion of a task.
- RE-9 (Ephemeral Environments): Every task pulse SHALL occur in a dedicated, ephemeral Git Worktree.

## 3. ATOMICITY & TRACEABILITY
- RE-10 (Commit Cadence): The Smith SHALL commit changes at the conclusion of every Green and Refactor phase.
- RE-11 (Traceability): The Smith SHALL prefix every commit message with the corresponding Task ID (e.g., `feat(S0001-B001-T01): ...`).
- RE-12 (Post-Pulse Reflection): The Foreman SHALL perform a documented 'Post-Pulse Reflection' after every task.

## 4. THE SPECIFICATIONS & REGISTRY
- RE-13 (Registry Primacy): The Registry JSON is the Primary Source of Truth. Markdown files are secondary views. Markdown documentation SHALL NOT contain status fields; statuses are managed exclusively within the Registry JSON.
- RE-14 (Persistence): High-level technical intent SHALL be stored as Specifications in `forge/registry/specifications/Sxxxx/specification.md`.
- RE-15 (EARS Syntax): Functional requirements in a Specification SHALL follow EARS syntax (Ubiquitous, Event-driven, State-driven, Optional, Unwanted-behavior). Every Specification SHALL include an Edge Case Catalog and Provable Properties Catalog.
- RE-16 (Specification Immutability): Operational agents (Smith, Inspector, Auditor) SHALL NOT modify Specification files (`Sxxxx`) or Blueprint Markdown. Only the Analyst or Planner may modify architectural intent.
- RE-17 (BDD Scenarios): The Analyst and Planner SHALL include mandatory BDD Scenarios (GIVEN/WHEN/THEN) in the Edge Case Catalog. The Smith SHALL use these as drivers for the TDD Pulse.
- RE-18 (Technical Design Section): Every Blueprint (Bxxxx) SHALL include a Technical Design section. The Auditor SHALL verify implementation adherence to this intent.

## 5. SAFETY & GOVERNANCE
- RE-19 (Secrets Protection): Agents SHALL NOT commit, log, or transmit secrets or sensitive credentials.
- RE-20 (Dependency Governance): Agents SHALL obtain explicit human approval before adding/updating external libraries.
- RE-21 (The Quality Gate): The Chief SHALL review all tasks in the REVIEW phase and MUST obtain human approval before transitioning to APPROVED.
- RE-22 (Manual Integration): No code SHALL be merged into the `main` branch without manual execution of `forge merge` by the Director.
- RE-23 (Status Evolution): Higher-level entities (Blueprints, Specifications) SHALL compute status dynamically from tasks. Agents SHALL NOT manually override aggregate statuses.
- RE-24 (Technical Intent Audit): The Chief SHALL verify implementation satisfies the Technical Intent of the Specification, not just the Task Title.

## 6. THE INDUSTRIAL WORKFLOW
- RE-25 (Continuous Re-Scan): The Facility Governor SHALL operate in a continuous loop, re-scanning the Registry to discover new work.
- RE-26 (Bi-Directional Evolution): The facility SHALL support simultaneous top-down and bottom-up evolution of the Registry.
- RE-27 (Non-Blocking Autonomy): All facility components SHALL support non-interactive mode.
- RE-28 (Registry-Driven Orchestration): Agent hand-offs MUST be persisted in Registry JSON artifacts via the Pulse State.
- RE-29 (Static Analysis Gate): All code MUST pass quality gates mandated in `manifest.json` (e.g., clippy) without warnings.
- RE-30 (Style Compliance Gate): All code MUST adhere to formatting guidelines enforced by the style gate in `manifest.json`.
- RE-31 (Architectural Purity): The Smith SHALL ensure all business logic resides in side-effect-free "Pure Core" modules. The Auditor SHALL verify no impurity leaks exist.
- RE-32 (Adversarial Context Isolation): The Foreman SHALL ensure the Inspector and Auditor receive a fresh context window for every review pulse.
- RE-33 (Formal Hardening): The Smith SHALL apply formal verification (e.g., Kani) or property-based testing to critical Pure Core logic. The Inspector SHALL verify coverage and rigor.
- RE-34 (Mutation Efficacy Gate): The Smith SHALL ensure code maintains a high mutation score. The Auditor SHALL verify the test suite effectively detects regressions via mutation testing tools.

## 7. LLM-OPTIMIZED SOURCE STANDARDS (THE SCALPEL)
- RE-35 (Cognitive Thresholds): Agents SHALL maintain source and documentation files within "Cognitive Thresholds" optimized for atomic reasoning (e.g., <500 lines).
- RE-36 (Targeted Modularity): The Smith SHALL enforce targeted modularity, prioritizing Single Responsibility (SRP) at the module and file level.
- RE-37 (Decomposition at Source): The Planner SHALL design Blueprints and Tasks so their expected implementation adheres to SCALPEL standards. The modular structure MUST be explicitly defined in the Technical Design section (RE-18).
- RE-38 (Modularity Verification Gate): Adherence to SCALPEL standards is a mandatory Quality Gate requirement. The Auditor and Inspector SHALL reject tasks that introduce context-bloated files.

## 8. HUMAN-IN-THE-LOOP (HITL) GATES
- RE-39 (Approval Gates): Every major state transition (Vision, Plan, or Task Completion) SHALL be governed by a formal Human Approval Gate.
- RE-40 (The Automated Prompt): The preceding agent (Analyst, Planner, or Chief) SHALL provide a concise "State Change Summary" in the Pulse State. The incoming Orchestrator (Foreman) SHALL present this summary to the Director via a Y/n prompt.
- RE-41 (Baton Persistence): Upon approval (Y), the Orchestrator SHALL automatically synchronize the Registry (if in a workspace) and trigger the NEXT_ROLE. Upon rejection (N), the system SHALL re-spawn the preceding agent for refinement or Crisis Dialogue.
- RE-42 (Dependency Governance Gate): Every addition or update of external libraries (RE-20) SHALL be presented as a dedicated HITL Gate before the Smith proceeds with implementation.

## 9. CONTINUOUS SELF-CORRECTION (THE STRANGE LOOP)
- RE-43 (Verification-First Mandate): The Smith SHALL document a "Verification Strategy" (including test plan and edge cases) in the workspace BEFORE writing implementation code. The Inspector SHALL verify this strategy exists.
- RE-44 (The Strange Loop): The Foreman SHALL collect all "Lessons" from the Pulse State. The Governor SHALL present a **digested** summary of new and recurring Lessons to the Director via a Human-in-the-Loop (HITL) gate. Upon Director approval, the Governor SHALL automatically append validated patterns to the `# --- BEGIN FORGE LESSONS ---` block in `GEMINI.md`, merging related or redundant insights into concise, actionable directives to maintain a lean global context.
- RE-45 (Adversarial Skepticism): The Inspector and Auditor SHALL operate with "Skeptical Staff Engineer" personas, actively seeking to disprove the correctness and protocol compliance of the implementation rather than merely verifying success.

## 10. CLEAN CODE & SIMPLICITY (THE SCALPEL EXTENSION)
- RE-46 (The YAGNI Mandate): The Smith SHALL prioritize simplicity and readability over technical cleverness. Speculative features or premature abstractions (You Ain't Gonna Need It) are strictly PROHIBITED.
- RE-47 (The Boy Scout Rule): Within the scope of the assigned task, the Smith SHALL leave the code cleaner than it was found (e.g., fixing minor typos, improving variable names, or updating outdated comments in related files).
- RE-48 (Explicit Intent): Agents SHALL prefer explicit configuration and state over "magic" or hidden side effects. Every architectural decision MUST be documented in the code (via comments explaining **why**, not **what**).

## 11. GIT INDUSTRIAL STANDARDS
- RE-49 (Conventional Commits): Commit messages SHALL follow the Conventional Commits specification (type(scope): description) immediately following the Task ID prefix. (Example: `feat(S0001-B001-T01): implement ID-based tool resolution`).
- RE-50 (Pre-Commit Quality Gate): The Smith SHALL NOT commit changes if mandated quality gates (e.g., `clippy`, `fmt`) or the current TDD tests fail. Every commit in the history MUST represent a "Green" state.
- RE-51 (Atomic Improvement Isolation): Improvements made under the Boy Scout Rule (RE-47) SHALL be committed as separate atomic commits from the primary feature work to maintain a clean, reviewable history.

## 12. RESILIENCE & SYSTEMIC HYGIENE
- RE-52 (Expected Failure Proof): During the RED phase (RE-1), the Smith SHALL verify that the test fails for the expected reason (by inspecting the error message).
- RE-53 (Sister-Bug Sweep): When fixing a bug or protocol violation, the agent SHALL proactively search for the same "broken pattern" elsewhere in the codebase to ensure a systemic fix.
- RE-54 (Clean Slate Rework): If a task is rejected by verification agents, the Foreman SHALL reset the workspace to the last known "Green" commit before re-spawning implementation agents to prevent error compounding.

## 13. IDENTIFIER STANDARDS
- RE-55 (1-Based Indexing): All hierarchical IDs (Sxxxx, Byyy, Tzz) SHALL start indexing at 1 (e.g., S0001, B001, T01). Zero-based indexing (e.g., S0000, B000, T00) is strictly PROHIBITED to prevent off-by-one errors and maintain industrial clarity.
- RE-56 (Fixed-Width Identifiers): All hierarchical IDs SHALL use fixed-width padding to ensure lexicographical sorting and uniform traceability: Specifications (Sxxxx) = 4 digits, Blueprints (Byyy) = 3 digits, Tasks (Tzz) = 2 digits.

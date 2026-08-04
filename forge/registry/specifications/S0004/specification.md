# S0004: AGENT ORCHESTRATION (THE ANVIL)

## 1. STATEMENT OF INTENT
- INTENT: Define the evolution from external-agent dependency to self-contained, native manufacturing via a Discovery and PoC-led process.
- GOAL: Integrate an embeddable Rust-native reasoning library (Rig, primary candidate) to serve as the foundation for the Anvil, composing with the existing Furnace MCP server rather than reimplementing tool execution.
- GOAL: Scope the native engine to the autonomous tactical roles (Smith, Inspector, Auditor) first; Vision/Plan and other interactive/HITL roles remain on the Bridge (S0016) until a dedicated future spec addresses native interactive reasoning.
- GOAL: Implement the "Language Proof" PoC to verify native manufacturing on a non-Rust project, validated through the fully protocol-wrapped engine (not a bare library call).
- GOAL: Achieve industrial-grade reasoning with built-in stagnation detection, protocol enforcement, and a staged, reversible rollout path.

## 2. DISCOVERY & SELECTION PHASE (AMENDMENT — see also Section 7)
- Ubiquitous: The system SHALL perform a technical evaluation of embeddable Rust agent libraries, scored against an explicit rubric (Section 7.1) including static-linking compatibility with the zero-dependency portable binary requirement (S0018).
- Preliminary Finding (pending B002-T01 spike confirmation): **Rig** is the leading candidate — MIT-licensed, explicitly designed as an embeddable library, 20+ provider support including Gemini, native tool-calling, and documented MCP composition support that should allow direct composition with the existing Furnace MCP server rather than requiring a hand-written per-tool adapter layer.
- Preliminary Finding: **Zerostack** is eliminated from consideration — it is a standalone CLI application, not an embeddable library (readopting it would reintroduce the external-process dependency this spec exists to remove), and it is GPL-3.0-licensed, incompatible with this project's MIT license without a Director-approved license change.
- Preliminary Finding: **Goose** is deprioritized pending verification that an embeddable library crate exists separate from its CLI application; if none exists, it is eliminated for the same reason as Zerostack.
- Ubiquitous: A hand-rolled minimal client (thin LLM API client + turn loop, no framework) SHALL remain the fallback option if Rig's dependency footprint proves incompatible with static linking.
- Ubiquitous: The evaluation SHALL culminate in a confirmed "Way Forward" decision record in Section 7 (ADR), superseding the preliminary findings above once the B002-T01 spike is complete.

## 3. FUNCTIONAL REQUIREMENTS (EARS)

### 3.1 The Anvil Core (Engine)
- Ubiquitous: The facility SHALL integrate the selected embeddable Rust-native reasoning library, eliminating dependency on external binary runners for the roles in scope (Section 3.5).
- Ubiquitous: The Anvil Engine SHALL handle LLM provider communication, managing rate-limiting and backoff internally.
- Ubiquitous: The Anvil Engine SHALL NOT implement its own tool-execution logic; all tool calls SHALL be dispatched to the existing Furnace MCP server, preserving Furnace's single-authority role for protocol enforcement and Registry mutation.

### 3.2 Protocol Enforcement (The Factory Wrapper)
- Ubiquitous: The Anvil SHALL wrap the selected engine with the **Forge Protocol Enforcer**, ensuring all agent actions comply with global mandates (RE-01 to RE-68).
- Ubiquitous: The system SHALL strictly enforce Git Worktree (RE-12) and Sandboxing (S0008) boundaries during the reasoning loop.
- Ubiquitous: Role and scope gating SHALL be enforced by reusing Furnace's existing role/scope-gate logic; the native engine SHALL NOT reimplement or bypass this logic.

### 3.3 Unified Audit & Stagnation Detection
- Ubiquitous: The system SHALL stream every reasoning step and tool call directly into the **existing** Forge Audit Log format (`pure::audit`); a second, parallel logging schema is PROHIBITED.
- Ubiquitous: The system SHALL detect "Cognitive Stagnation" (repetitive tool-call signatures) and terminate pulses that exceed Turn Loop thresholds with a `StagnationError`.

### 3.4 MCP & Persona Integration
- Ubiquitous: The system SHALL compose the selected engine's own MCP client with the Furnace MCP server (over the existing SSE/stdio transport) rather than collapsing Anvil and Furnace into a single process, preserving Furnace's shared-singleton concurrency model across parallel worktrees.
- Ubiquitous: The system SHALL load and inject agent specifications into the engine's reasoning context.

### 3.5 Scope & Staged Rollout
- Ubiquitous: The native engine SHALL be adopted role-by-role via a feature flag (e.g. `FORGE_ANVIL_ROLES`), starting with the lowest-risk read-only role (Inspector), with a fallback to the existing `agy`/`gemini` executor preserved until each role is proven.
- Ubiquitous: Scope for this specification SHALL be limited to autonomous tactical roles (Smith, Inspector, Auditor); Foreman/Chief SHALL be permitted to follow once those three are proven stable.
- Unwanted: IF the native engine is requested for Vision, Plan, Analyst, or Planner personas, THEN the system SHALL reject it — these interactive/HITL roles remain on the Interactive Agent Shell (S0016, "the Bridge") until a dedicated future specification addresses native interactive reasoning.

### 3.6 Credential Handling
- Ubiquitous: LLM provider API credentials SHALL be read from environment variables and SHALL NEVER appear in logs, findings, audit entries, or error messages (extends RE-34 to the native engine's own code paths).

### 3.7 Hermetic Testability
- Ubiquitous: The system SHALL provide a fixture-recording ("cassette") mock reasoning client, enabling deterministic, hermetic tests of the turn-loop and protocol wrapper without live API calls in CI.

## 4. PROOF OF CONCEPT (THE LANGUAGE PROOF)
- Ubiquitous: The system SHALL be verified by executing a successful TDD pulse on a non-Rust project (e.g., Python) using the native Anvil Engine, fully wrapped with protocol enforcement, audit logging, and stagnation detection (not a bare library call).
- Ubiquitous: The PoC SHALL prove that the engine can initialize, reason, and verify a "foreign" stack without host environment leaks.

## 5. VERIFICATION-FIRST DESIGN (RE-20)

### 5.1 Edge Case Catalog
- Cognitive Stagnation: GIVEN a repeating tool call loop, WHEN the turn limit is reached, THEN the pulse SHALL terminate with a `StagnationError`.
- Protocol Violation: GIVEN an engine attempting to modify a file outside the worktree, THEN the Forge Wrapper SHALL block the action and report a protocol error.
- Provider Failure: GIVEN a persistent LLM API failure, THEN the engine SHALL gracefully checkpoint the pulse and STAND DOWN for human intervention, reusing `pure::error_classification` for transient-vs-fatal classification.
- Credential Leak Attempt: GIVEN an error or panic occurs during a provider call, WHEN the error is logged or reported, THEN the raw API credential SHALL NOT appear anywhere in the output.
- MCP Composition Failure: GIVEN the Furnace MCP server is unreachable, WHEN the Anvil attempts to dispatch a tool call, THEN the pulse SHALL fail gracefully with a retryable error rather than silently executing the tool locally.
- Rollback: GIVEN the native engine is enabled for a role via feature flag, WHEN it fails repeatedly, THEN the Director SHALL be able to disable the flag and fall back to the existing `agy`/`gemini` executor without a code change.

### 5.2 Provable Properties (Invariants)
- P-1 (Traceability): 100% of tool calls SHALL be logged with timestamps and outcomes.
- P-2 (Containment): No agent process SHALL be capable of escaping the Sandboxed Worktree boundary.
- P-3 (Credential Immunity): No API credential SHALL ever be persisted in any log, audit entry, finding, or error artifact.
- P-4 (Single Tool Authority): No tool call SHALL ever execute outside of the Furnace MCP server; the native engine holds zero local tool-execution logic.

## 6. SUCCESS CRITERIA
- Native Manufacturing: Successful completion of a TDD pulse using only the native Anvil Engine, for each of the three in-scope roles (Smith, Inspector, Auditor).
- Zero External Path Dependency: Elimination of requirements for external binary paths (e.g., `gemini`/`agy` CLI) for in-scope roles.
- Reversibility: Every role migration is independently feature-flaggable and reversible without a code change.
- Performance: Reasoning overhead (turn loop processing) SHALL add < 50ms latency per step.
- Portability: The selected engine SHALL compile into the existing static, zero-dependency portable binary (S0018) without introducing dynamic runtime dependencies.

## 7. ALTERNATIVES CONSIDERED (ADR)
- **Hand-rolled Reasoning Loop:** Evaluated but deferred in favor of specialized library integration to accelerate industrial readiness. Retained as the fallback option if the selected library's dependency footprint proves incompatible with static linking.
- **External CLI runners:** Current state; rejected for long-term portability and zero-dependency goals.

### 7.1 Evaluation Rubric (Amendment)
- Static-linking / zero-dependency compatibility (S0018 alignment) — hard requirement.
- Native MCP composition support (avoids hand-written per-tool adapters against Furnace).
- Provider breadth, including continuity with the current Gemini/Antigravity model family.
- License compatibility with this project's MIT license.
- Maturity/maintenance signal (stars, downloads, release cadence).

### 7.2 Preliminary Findings (Amendment — pending B002-T01 spike; not yet a final decision)
- **Rig:** MIT license; explicitly designed as an embeddable library ("scales from a tiny prototype to a production service, no framework lock-in"); 20+ providers including Gemini; native tool-calling via a typed macro system; documented MCP server composition. Leading candidate.
- **Zerostack:** Eliminated. Confirmed via its own documentation to be "a standalone CLI application rather than an embeddable library" — adopting it would reintroduce an external-process dependency. Also GPL-3.0-licensed, incompatible with this project's MIT license.
- **Goose:** Deprioritized pending confirmation of an embeddable library crate distinct from its CLI application.

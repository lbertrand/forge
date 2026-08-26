# S0004: AGENT ORCHESTRATION (THE ANVIL)

## 1. STATEMENT OF INTENT
- INTENT: Define the evolution from external-agent dependency to self-contained, native manufacturing via a Discovery and PoC-led process.
- SCOPE: Embedded Rust reasoning engine integration (Rig candidate), Furnace MCP composition, protocol enforcement wrapper, stagnation detection, and staged feature-flagged rollout.
- GOAL: Achieve industrial-grade reasoning with built-in stagnation detection, protocol enforcement, and a staged, reversible rollout path.
- CLOSED LOOP (RE-79): Task trigger / role prompt -> Anvil turn loop & provider interaction -> Furnace MCP dispatch & protocol-wrapped state mutation -> Streamed audit log feedback & terminal / status dashboard.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Core Capabilities
- Ubiquitous: The facility SHALL integrate the selected embeddable Rust-native reasoning library, eliminating dependency on external binary runners for tactical roles.
- Ubiquitous: The Anvil Engine SHALL handle LLM provider communication, managing rate-limiting and backoff internally.
- Ubiquitous: The Anvil Engine SHALL NOT implement its own tool-execution logic; all tool calls SHALL be dispatched to the existing Furnace MCP server.
- Ubiquitous: The Anvil SHALL wrap the selected engine with the Forge Protocol Enforcer, ensuring all agent actions comply with global mandates.
- Ubiquitous: The system SHALL strictly enforce Git Worktree and Sandboxing boundaries during the reasoning loop.
- Ubiquitous: The system SHALL stream every reasoning step and tool call directly into the existing Forge Audit Log format (`pure::audit`).
- Ubiquitous: The system SHALL detect Cognitive Stagnation (repetitive tool-call signatures) and terminate pulses exceeding Turn Loop thresholds with a `StagnationError`.
- Ubiquitous: The system SHALL compose the selected engine's own MCP client with the Furnace MCP server over SSE/stdio transport.
- Ubiquitous: The system SHALL load and inject agent specifications into the engine's reasoning context.
- Ubiquitous: LLM provider API credentials SHALL be read from environment variables and SHALL NOT appear in logs, findings, or error messages.
- Ubiquitous: The system SHALL provide a fixture-recording ("cassette") mock reasoning client for deterministic, hermetic testing.

### 2.2 Operational Lifecycle (RE-80)
- Event-driven: WHEN provider credentials or engine configurations are uninitialized, the system SHALL prompt for setup or read from environment variables.
- Ubiquitous: The system SHALL provide persistent access via feature flags (e.g. `FORGE_ANVIL_ROLES`) and environment variables to inspect, toggle, or reconfigure active reasoning engines per role.
- State-driven: WHILE reasoning pulses are active, the system SHALL display live turn status and provider health indicators.
- Unwanted: IF persistent API failure or stagnation occurs, the system SHALL checkpoint pulse state, log actionable errors, and provide rollback/stand-down flows.

### 2.3 Observable Presentation / Consumer Interface (RE-79)
- Event-driven: WHEN reasoning steps or tool calls execute, the system SHALL stream output to the unified audit log and terminal consumer interface.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Cognitive Stagnation: GIVEN a repeating tool call loop WHEN the turn limit is reached THEN the pulse SHALL terminate with a `StagnationError`.
- Protocol Violation: GIVEN an engine attempting to modify a file outside the worktree WHEN tool execution begins THEN the Forge Wrapper SHALL block the action and report a protocol error.
- Provider Failure: GIVEN a persistent LLM API failure WHEN a pulse runs THEN the engine SHALL gracefully checkpoint the pulse and STAND DOWN for human intervention.
- Credential Leak Attempt: GIVEN an error or panic occurs during a provider call WHEN the error is logged or reported THEN the raw API credential SHALL NOT appear anywhere in the output.
- MCP Composition Failure: GIVEN the Furnace MCP server is unreachable WHEN the Anvil attempts to dispatch a tool call THEN the pulse SHALL fail gracefully with a retryable error.
- Rollback: GIVEN the native engine is enabled for a role via feature flag WHEN it fails repeatedly THEN the Director SHALL be able to disable the flag and fall back without code changes.

### 3.2 Provable Properties (Invariants)
- P-1 (Traceability): 100% of tool calls SHALL be logged with timestamps and outcomes.
- P-2 (Containment): No agent process SHALL be capable of escaping the Sandboxed Worktree boundary.
- P-3 (Credential Immunity): No API credential SHALL ever be persisted in any log, audit entry, finding, or error artifact.
- P-4 (Single Tool Authority): No tool call SHALL ever execute outside of the Furnace MCP server; the native engine holds zero local tool-execution logic.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Interactive/HITL roles (Vision, Plan, Analyst, Planner) remain on the Interactive Agent Shell (S0016).
- Non-Goal: Reimplementing tool-execution logic in Anvil (Furnace remains the single tool execution authority).

### 4.2 Technical Constraints (RE-35)
- Selected embeddable Rust agent library (e.g., `rig-core` or thin client).
- Zero external runtime binary dependencies for tactical roles.

### 4.3 Architectural Rationale
- Selected Approach: Compose embeddable native engine with existing Furnace MCP server.
- Alternatives Considered: Standalone CLI applications (Zerostack/Goose) — Discarded due to lack of embeddable library design or incompatible licensing.
- Expected Consequences: Requires maintaining adapter composition layer between engine and Furnace.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- Native Manufacturing: Successful completion of a TDD pulse using only the native Anvil Engine for in-scope roles.
- Zero External Path Dependency: Elimination of requirements for external binary paths for in-scope roles.
- Reversibility: Every role migration is independently feature-flaggable and reversible without code changes.
- Performance: Reasoning overhead adds < 50ms latency per step.

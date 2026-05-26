# S0004: AGENT ORCHESTRATION (THE ANVIL)

## 1. STATEMENT OF INTENT
- INTENT: Define the evolution from external-agent dependency to self-contained, native manufacturing via a Discovery and PoC-led process.
- GOAL: Evaluate and select a Rust-native reasoning engine (e.g., Rig, Goose, Zerostack) to serve as the foundation for the Anvil.
- GOAL: Implement the "Language Proof" PoC to verify native manufacturing on a non-Rust project.
- GOAL: Achieve industrial-grade reasoning with built-in stagnation detection and protocol enforcement.

## 2. DISCOVERY & SELECTION PHASE
- Ubiquitous: The system SHALL perform a technical evaluation of top Rust agent libraries:
    - **Rig:** Focus on type-safety, provider breadth, and library maturity.
    - **Goose:** Focus on native MCP support and "ready-to-run" capabilities.
    - **Zerostack:** Focus on Unix-philosophy, zero-copy optimization, and extreme portability (S0018 alignment).
- Ubiquitous: The evaluation SHALL culminate in a "Way Forward" decision record in Section 7 (ADR).

## 3. FUNCTIONAL REQUIREMENTS (EARS)

### 3.1 The Anvil Core (Engine)
- Ubiquitous: The facility SHALL integrate the selected Rust-native reasoning library, eliminating dependency on external binary runners.
- Ubiquitous: The Anvil Engine SHALL handle LLM provider communication, managing rate-limiting and backoff internally.

### 3.2 Protocol Enforcement (The Factory Wrapper)
- Ubiquitous: The Anvil SHALL wrap the selected engine with the **Forge Protocol Enforcer**, ensuring all agent actions comply with global mandates (RE-01 to RE-68).
- Ubiquitous: The system SHALL strictly enforce Git Worktree (RE-12) and Sandboxing (S0008) boundaries during the reasoning loop.

### 3.3 Unified Audit & Stagnation Detection
- Ubiquitous: The system SHALL stream every reasoning step and tool call directly into the Forge Audit Log and Findings Log.
- Ubiquitous: The system SHALL detect "Cognitive Stagnation" (repetitive patterns) and terminate pulses that exceed Turn Loop thresholds.

### 3.4 MCP & Persona Integration
- Ubiquitous: The system SHALL route all tool calls between the Anvil Engine and the Furnace MCP server via a type-safe dispatcher.
- Ubiquitous: The system SHALL load and inject agent specifications into the engine's reasoning context.

## 4. PROOF OF CONCEPT (THE LANGUAGE PROOF)
- Ubiquitous: The system SHALL be verified by executing a successful TDD pulse on a non-Rust project (e.g., Python) using the native Anvil Engine.
- Ubiquitous: The PoC SHALL prove that the engine can initialize, reason, and verify a "foreign" stack without host environment leaks.

## 5. VERIFICATION-FIRST DESIGN (RE-20)

### 5.1 Edge Case Catalog
- Cognitive Stagnation: GIVEN a repeating tool call loop, WHEN the turn limit is reached, THEN the pulse SHALL terminate with a `StagnationError`.
- Protocol Violation: GIVEN an engine attempting to modify a file outside the worktree, THEN the Forge Wrapper SHALL block the action and report a protocol error.
- Provider Failure: GIVEN a persistent LLM API failure, THEN the engine SHALL gracefully checkpoint the pulse and STAND DOWN for human intervention.

### 5.2 Provable Properties (Invariants)
- P-1 (Traceability): 100% of tool calls SHALL be logged with timestamps and outcomes.
- P-2 (Containment): No agent process SHALL be capable of escaping the Sandboxed Worktree boundary.

## 6. SUCCESS CRITERIA
- Native Manufacturing: Successful completion of a TDD pulse using only the native Anvil Engine.
- Zero External Path Dependency: Elimination of requirements for external binary paths (e.g., `gemini` CLI).
- Performance: Reasoning overhead (turn loop processing) SHALL add < 50ms latency per step.

## 7. ALTERNATIVES CONSIDERED (ADR)
- **Hand-rolled Reasoning Loop:** Evaluated but deferred in favor of specialized library integration to accelerate industrial readiness.
- **External CLIrunners:** Current state; rejected for long-term portability and zero-dependency goals.

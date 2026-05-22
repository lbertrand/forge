# S0004-B002: Anvil Discovery & PoC

## 1. Technical Design (ADR)

### 1.1 Context & Intent
To achieve full autonomy and eliminate external binary dependencies (like Gemini CLI), the Forge must integrate a native Rust reasoning engine ("The Anvil"). This phase focuses on evaluating existing libraries and proving the concept with a "Language Proof" on a non-Rust project.

### 1.2 Decision: Technical Evaluation
We will evaluate three primary candidates for the Anvil foundation:
- **Rig**: High-level abstraction, supports multiple providers, strong type safety.
- **Goose**: Optimized for MCP and tool-calling, potentially less flexible for custom protocol enforcement.
- **Zerostack**: Lightweight, modular, aligns with the "Scalpel" philosophy.

### 1.3 Decision: The Language Proof (Native)
The verification of the selected engine will be a "Language Proof" where a native-engine-driven pulse is executed against a Python project. This ensures the reasoning loop is robust enough to handle foreign technology stacks and tool outputs.

### 1.4 Alternatives Considered
- **Custom Reasoning Loop**: Rejected. Using a specialized library provides a faster path to industrial readiness.
- **Stay with CLI Runners**: Current state; rejected for long-term portability.

### 1.5 Consequences
- Elimination of `agy`/`gemini` dependency for core reasoning.
- Improved latency and tool-call reliability.
- Foundation for "Offline Reasoning" (local models) in future specifications.

## 2. Implementation Plan (Tasks)

- **T22: Technical Evaluation**: Hands-on trial of Rig, Goose, and Zerostack. Document findings in a memorandum.
- **T23: Language Proof PoC**: Implement a minimal TDD pulse using the selected engine on a Python/Pytest project.
- **T24: Way Forward Memorandum**: Final selection and architecture design for full Anvil integration (B003).

## 3. Edge Case Catalog (BDD)

### 3.1 Model Swap
- **GIVEN** The native Anvil engine
- **WHEN** Swapping between OpenAI and Anthropic via configuration
- **THEN** The reasoning loop SHALL remain consistent and the protocol SHALL be enforced identically.

### 3.2 Foreign Error Handling
- **GIVEN** A Python pulse failing with a `traceback`
- **WHEN** The native Anvil engine receives the error output
- **THEN** It SHALL correctly identify the failure and reason about a fix without CLI-runner overhead.

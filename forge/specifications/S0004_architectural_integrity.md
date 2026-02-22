# S0004: ARCHITECTURAL INTEGRITY
Status: IMPLEMENTATION

## 1. STATEMENT OF INTENT
As the Forge facility evolves, its core orchestration components—specifically the Facility Governor and subagent management systems—must maintain high modularity, low coupling, and strict separation of concerns. This specification defines the architectural standards for decomposing large orchestration modules and centralizing shared industrial services to prevent technical debt from compromising Level 4 Autonomy.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 Modularity & Decomposition
- **Ubiquitous:** The system shall decompose large command modules (e.g., `work.rs`) into discrete sub-modules based on logical domains: Orchestration Loop, Pulse Processing, Subagent Management, and Escalation Logic.
- **Ubiquitous:** The system shall externalize large test suites (e.g., those exceeding 1,000 lines) into dedicated `tests.rs` files or test directories to maintain the readability of implementation code.

### 2.2 Shared Industrial Services
- **Ubiquitous:** The facility shall centralize core orchestration services (Logging, Timestamping, Error Handling) into `forge-core` to ensure consistent industrial reporting across all phases (Vision, Plan, Work, Review).
- **Ubiquitous:** The system shall provide a standardized **Subagent Spawning Interface** accessible to all facility commands, eliminating redundant implementations of `goose` execution logic (B0004-T02).
- **Ubiquitous:** The system shall use a **Robust Recipe Loader** that parses YAML assets to preserve the agent's full persona (`prompt` and `instructions`) during sub-agent initialization (B0003-T16).
- **Ubiquitous:** The system shall implement a **Subagent Feedback Loop** where the `subagent` tool returns a structured "Pulse Summary" (Findings, Verdict, Context) to the parent agent (B0004-T10).

### 2.3 State Machine Formalization
- **Ubiquitous:** The system shall formalize task state transitions within `forge-core`, ensuring that status updates (e.g., `PENDING` -> `READY`) are validated against industrial protocols before being persisted.
- **Ubiquitous:** The task state machine shall automatically handle context updates, including timestamping and failure count management, during every transition.

### 2.4 Shared Workflows
- **Ubiquitous:** Common Git operations used across the facility (Merging, Diffing, Worktree management) shall be abstracted into shared utilities within `forge-core` to ensure uniform behavior and error handling.

## 3. TECHNICAL CONSTRAINTS
- **RE-4 Compliance:** All refactored modules and new abstractions MUST maintain 100% line coverage.
- **Dependency Direction:** Command modules (`forge-cli`) shall depend on abstractions in `forge-core`; `forge-core` shall remain agnostic of CLI-specific UI/UX logic.
- **Zero-Regression Policy:** Refactoring must not alter the external behavior of the Governor pulse or agent protocols.

## 4. SUCCESS CRITERIA
- `work.rs` implementation code is reduced to fewer than 500 lines through decomposition.
- Subagent spawning logic is unified into a single, shared implementation.
- All task state transitions are managed by a centralized, validated state machine.
- 100% line coverage is maintained across all refactored components.

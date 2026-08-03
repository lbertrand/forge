# S0016: INTERACTIVE AGENT SHELL (THE BRIDGE)

## 1. STATEMENT OF INTENT
- INTENT: Enable human-in-the-loop (HITL) interactive reasoning for strategic phases (Vision/Plan) by leveraging the `gemini` CLI's native chat mode.
- GOAL: Establish a pragmatic functional bridge for `forge vision` and `forge plan` while the native Anvil Engine (S0004) is under development.
- GOAL: Provide a zero-overhead interface for real-time collaboration between the Director and specialized agent personas.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 Interactive Hand-off
- Ubiquitous: The system SHALL support an `is_interactive` mode in the `AgentExecutor` and `spawner.rs`.
- Event-driven: When `is_interactive` is true, the system SHALL inherit the parent process's `stdin`, `stdout`, and `stderr` for the agent process.
- Ubiquitous: When in interactive mode, the system SHALL omit the `-y` (auto-approve) flag from the `gemini` CLI command.
- Ubiquitous: When in interactive mode, the system SHALL bypass the asynchronous log-reading and timeout-monitoring logic (reserved for the Director's manual control).

### 2.2 Persona Ignition
- Ubiquitous: The `forge vision` command SHALL spark an Analyst persona in interactive mode.
- Ubiquitous: The `forge plan` command SHALL spark a Planner persona in interactive mode.
- Ubiquitous: The system SHALL automatically inject the current Registry context into the initial prompt of the interactive session.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- TTY Inheritance: GIVEN an interactive spawn call, WHEN the agent starts, THEN the user SHALL be able to type input directly into the terminal and receive real-time output.
- Signal Propagation: GIVEN an active interactive session, WHEN the user sends `SIGINT` (Ctrl+C), THEN the signal SHALL be correctly propagated to the child agent process.

### 3.2 Provable Properties (Invariants)
- P-1 (Full TTY Inheritance): Whenever `is_interactive` is true, all three of stdin, stdout, and stderr SHALL be inherited from the parent process — no partial inheritance shall occur.
- P-2 (Monitoring Bypass): No interactive session SHALL be subject to the standard asynchronous log-reading or timeout-monitoring path used by tactical agent spawns (Foreman, Smith, Inspector, Auditor, Integrator).

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: A native in-process reasoning engine — the Bridge is an explicit stopgap "while the native Anvil Engine (S0004) is under development"; building that engine is out of scope here.
- Non-Goal: Non-interactive/automated execution of the Vision or Plan phases — these strategic phases mandate direct HITL chat; there is no headless mode for them in this spec.
- Non-Goal: Asynchronous log capture, timeout enforcement, or crash recovery during an interactive session — these are bypassed entirely (2.1) and reserved for the Director's manual control.
- Non-Goal: Persisting the full interactive transcript — only the initial prompt and final outcome are recorded in the audit log, not the turn-by-turn conversation.

### 4.2 Technical Constraints (RE-35)
- `tokio::process::Command` with `Stdio::inherit()`: existing dependency, no new approval needed (the blueprint mandates "Zero new dependencies added to the `forge-cli` for this bridge").
- `gemini` CLI: existing external dependency; interactive mode is reached by omitting the `-y` auto-approve flag, not via a new integration surface.

### 4.3 Architectural Rationale
- Selected Approach: TTY inheritance ("the Bridge") — hand the parent process's stdin/stdout/stderr directly to the child agent process for the Vision and Plan phases, bypassing Forge's own log-capture/timeout-monitoring machinery.
- Alternatives Considered: Building a native interactive reasoning loop inside `forge-cli` (the Anvil Engine, S0004) — discarded because S0004 is still under development and not yet available; automating Vision/Plan the same way tactical roles run (async, log-captured, timeout-monitored) — discarded because these strategic phases require direct HITL collaboration by definition (the "ultimate HITL gate," per the blueprint's RE-36 success criterion).
- Expected Consequences: While an interactive session runs, Forge has zero supervisory visibility into it — no log capture, no timeout enforcement, no automated crash recovery. This is accepted because the Director is directly present at the terminal for the whole session. The Bridge is explicitly a temporary measure; it may be deprecated once S0004 (Anvil Engine) lands.

## 5. TECHNICAL DEVIATIONS
- Deviation: Every other spawned agent role (Foreman, Smith, Inspector, Auditor, Integrator) follows Forge's standard captured/monitored spawn contract — asynchronous log reading plus timeout-based supervision. The Interactive Agent Shell deliberately breaks this contract for the `forge vision` and `forge plan` launchers only: per 2.1, `is_interactive` sessions inherit the parent TTY directly and bypass both the log-reader and the timeout monitor. This trades automated supervision for real-time HITL collaboration and is scoped exclusively to the two strategic-phase launchers — no tactical agent dispatch path is affected.

## 6. SUCCESS CRITERIA
- Interactive MVP: Successful completion of an interactive `forge vision` session where the Director chats with the Analyst.
- Traceability: Initial prompt and final outcome are recorded in the task's audit log despite the session being interactive.

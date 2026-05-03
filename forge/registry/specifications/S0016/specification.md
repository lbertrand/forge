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

## 5. SUCCESS CRITERIA
- Interactive MVP: Successful completion of an interactive `forge vision` session where the Director chats with the Analyst.
- Traceability: Initial prompt and final outcome are recorded in the task's audit log despite the session being interactive.

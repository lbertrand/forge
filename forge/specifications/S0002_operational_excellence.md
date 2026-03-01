# S0002: OPERATIONAL EXCELLENCE (THE TEAM)
Status: IMPLEMENTATION
## 1. STATEMENT OF INTENT
This specification defines the behaviors, responsibilities, and technical contracts for the decentralized team of agents within Forge. It formalizes the recipes for the Foreman, Smith, Inspector, Auditor, and Chief personas, ensuring strict adherence to the Forge Production Protocol.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 The Foreman (The Orchestrator)
- Ubiquitous: The system shall ensure the Foreman manages the lifecycle of a task from `PENDING` to `REVIEW`.
- Ubiquitous: The system shall delegate technical work to sub-agents (Smith, Inspector, Auditor) via the `subagent` tool.
- Ubiquitous: The system shall strictly prohibit the Foreman from performing manual implementation or technical verification; all industrial gates MUST be satisfied via specialized sub-agents.
- Ubiquitous: The system shall provide a "Contract" to sub-agents containing the Task ID, Specification snippet, and Protocol.
- Ubiquitous: The system shall verify recipe versions against the Forge Registry before spawning sub-agents.
- Ubiquitous: The system shall ensure the Foreman performs a **"Post-Pulse Reflection"** after each task integration, identifying operational friction and proposing new tasks or recipe refinements to the Planner.
- Ubiquitous: The system shall mandate a "Strategic Sync Session" with the Analyst at the conclusion of every Blueprint (Bxxxx) integration to ensure the Product Vision (S0000) remains aligned with the facility's evolved maturity.
- Event-driven: When a task is blocked, the system shall skip it and move to the next available task in the dependency graph.

### 2.2 The Planner (The Architect)
- Ubiquitous: The system shall implement a Planner to decompose Specifications (Sxxxx) into Blueprints (Bxxxx) and atomic Tasks (Txxx).
- Ubiquitous: The system shall ensure the Planner resolves technical blockers by revising Blueprints and resetting Task statuses.
- Event-driven: When a Blueprint revision impacts the high-level Product Vision (S0000), the system shall spawn the **Analyst** for a Strategic alignment pulse.

### 2.2 The Smith (The Builder)
- Ubiquitous: The system shall ensure the Smith executes the TDD pulse (Red-Green-Refactor) strictly.
- Ubiquitous: The system shall prohibit the Smith from writing implementation code until a failing test is established.
- Ubiquitous: The system shall ensure the Smith commits changes at the end of every Green and Refactor phase.

### 2.3 The Inspector & Auditor (The Quality Gate)
- Ubiquitous: The system shall ensure the Inspector validates functional correctness against the EARS requirements.
- Ubiquitous: The system shall ensure the Auditor enforces protocol compliance (e.g., commit message formats, no secrets).
- Ubiquitous: The system shall ensure the Auditor enforces a **"Zero Untracked Files"** policy, ensuring the task workspace is completely sanitary before approval.
- Ubiquitous: The system shall ensure the Auditor verifies that 100% line coverage is maintained.

### 2.4 The Chief (The Lead Engineer)
- Ubiquitous: The system shall implement a Chief to facilitate the Quality Gate by presenting a **Review Package** to the Director.
- Ubiquitous: The system shall implement a **Human-in-the-loop (HITL)** block, requiring explicit Director confirmation before a task can be transitioned to `READY FOR MERGE`.
- Event-driven: When the Director approves a task, the system shall mark it as `READY FOR MERGE`.
- Event-driven: When a task is rejected, the system shall provide feedback and transition it to `PENDING` (Implementation Rework) or escalate to `DEAD-LETTER` (Design Rework).
- Ubiquitous: During the initial bootstrap phase (before the Chief is fully operational), the system shall use the **Analyst Recipe** to perform technical reviews of the Infrastructure.

### 2.5 Resource Isolation
- Ubiquitous: All tasks running in parallel shall use ephemeral/randomized network ports and isolated database instances to prevent collision.
- Ubiquitous: (RE-33) The system shall provide **Standardized Workspace Test Utilities** to ensure consistent binary resolution and environment setup across all modules.
- Ubiquitous: (RE-34) The system shall support **Adaptive Subagent Timeouts**, allowing the Foreman to increase the execution limit for complex REWORK or TDD pulses.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- **Adversarial Blindness:** The Inspector fails to identify a critical logical flaw due to incomplete Specification (Sxxxx).
- **Adversarial Hallucination:** The Inspector identifies a "flaw" that is actually correct behavior, leading to unnecessary Smith rework.
- **Context Truncation:** The Specification or Code Diff is too large for the Inspector's fresh context window, leading to partial verification.
- **Impurity Leak:** The Smith accidentally includes a side-effect (e.g., `println!`) within the Pure Core that is not caught by the Auditor.
- **Formal Proof Timeout:** A complex formal verification task (e.g., Kani) exceeding the allocated pulse time.

### 3.2 Provable Properties (Invariants)
- **Reviewer Objectivity:** The Inspector and Auditor shall never have access to the Smith's conversation history during the review pulse.
- **Boundary Integrity:** The Pure Core shall have zero imports or direct calls to the Effectful Shell.
- **Functional Correspondence:** Every EARS requirement in the Specification shall map to at least one test case and its corresponding implementation block.
- **Signature Mandate:** No task shall transition to REVIEW status without a timestamped and cryptographically signed (or equivalent unique identifier) verification log from both the Inspector and Auditor.

## 4. TECHNICAL CONSTRAINTS
- **Recipe Format:** YAML files stored in `.goose/recipes/`.
- **Tooling:** Use `pytest` (for Python), `cargo test` (for Rust), or other language-specific runners.
- **Coverage:** Use `tarpaulin` (Rust), `coverage.py` (Python), etc.

## 4. SUCCESS CRITERIA
- 100% of tasks processed by the Foreman follow the TDD pulse.
- 0% of code merged without Inspector/Auditor approval.
- The Chief successfully generates Review Packages for all completed tasks.
- 100% of merges require explicit Director approval via the Chief's HITL gate.

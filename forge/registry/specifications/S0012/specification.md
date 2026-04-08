# S0012: INDUSTRIAL FLOW ORCHESTRATION

## 1. STATEMENT OF INTENT
- INTENT: Formalize the interaction between autonomous agents, the Facility Governor, and the Director (Human) to ensure continuous production while maintaining high-fidelity governance.
- GOAL: Establish a single, human-gated interactive flow as the exclusive operational paradigm, replacing unsupervised autonomous transitions.
- REFERENCE: See `forge/registry/specifications/S0012/workflow_design.md` for detailed step-by-step operational procedures.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 Governor Sovereignty
- Ubiquitous: The Governor SHALL be the singular active persona across all control commands (`vision`, `plan`, `work`).
- Ubiquitous: Only the Governor SHALL interact with the human Director for final status transitions and approval gates.
- Event-driven: When a sub-agent pulse concludes, the system SHALL handover the TTY back to the Governor.

### 2.2 Orchestration Phases
- State-driven: If a specification is in DRAFT or MISSING, the Analyst SHALL lead a Vision Elicitation pulse to move the state to PROPOSED.
- State-driven: If an entity is in PROPOSED status, the Governor SHALL trigger a Human-in-the-Loop (HITL) gate for Director approval.
- Event-driven: When the Director approves a PROPOSED entity, the system SHALL transition the status to APPROVED.
- Ubiquitous: The `work` command SHALL terminate upon any task reaching APPROVED status to facilitate manual integration.

### 2.3 TTY & Interaction Mandates
- Ubiquitous: Strategic sub-agents (Planner, Analyst) SHALL inherit the Governor's TTY for interactive dialogue and SHALL NOT use the `-y` auto-approval flag.
- Ubiquitous: Production sub-agents (Smith, Auditor, Inspector) SHALL operate with the `-y` flag and SHALL pipe all output to structured logs.

## 3. VERIFICATION-FIRST DESIGN (RE-5)

### 3.1 Edge Case Catalog
- Rejection Resumption: GIVEN an entity in PROPOSED status, WHEN the Director rejects the proposal, THEN the system SHALL immediately respawn the preceding sub-agent for refinement.
- Sequential Dependency: GIVEN multiple APPROVED tasks, WHEN the Governor initiates the `work` loop, THEN it SHALL compute the effective READY state and process them strictly sequentially to ensure architectural integrity.
- Crisis Resumption: GIVEN a task observed as STUCK or DEAD-LETTER based on pulse data, WHEN the Governor detects the crisis, THEN it SHALL initiate a Strategic Crisis Dialogue with the Planner.

### 3.2 Provable Properties (Invariants)
- P-1 (Human Sovereignty): No status transition to APPROVED SHALL occur without an explicit Director approval record.
- P-2 (Persona Singularity): At most one Governor instance SHALL be active per facility at any given time.
- P-3 (Handover Integrity): The interactive TTY state MUST be preserved across sub-agent handovers.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Parallel execution of multiple task implementation pulses (The facility prioritizes sequential integrity).
- Non-Goal: Automatic recovery from git merge conflicts (Conflicts require manual Director intervention).
- Non-Goal: Unsupervised "auto-merge" of COMPLETED tasks into the main branch.

### 4.2 Technical Core (Technology Stack)
- **TTY Management:** `std::io::stdin/stdout` inheritance for sub-processes.
- **State Persistence:** Registry JSON updates via `AtomicTransaction`.
- **Signaling:** POSIX signals for graceful sub-agent termination during TTY handovers.

### 4.3 Alternative Exploration (Divergent Thinking)
- **Path A: Full Background Swarm:** Allowing multiple agents to run tasks in parallel and only presenting a final batch for review. 
    - *Discarded:* Too difficult for a human to govern effectively; leads to "context explosion" and higher risk of architectural drift.
- **Path B: Sequential Gated Flow (Selected):** One task at a time, with explicit human gates for every transition. 
    - *Rationale:* Aligns with the "Genetic Code" philosophy—rigorous oversight at the cost of slight latency ensures long-term facility health.

## 5. SUCCESS CRITERIA
- RE-33 Compliance: 100% of major state transitions are governed by a formal Human Approval Gate.
- INTERACTION_FIDELITY: Zero "zombie" processes or orphaned TTY sessions during agent handovers.
- GOVERNANCE_VELOCITY: Total "Exploration Tax" remains below 10% of total pulse turns.

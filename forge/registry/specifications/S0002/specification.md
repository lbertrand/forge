# S0002: OPERATIONAL EXCELLENCE (THE TEAM)

## 1. STATEMENT OF INTENT
- INTENT: Define behaviors, responsibilities, and technical contracts for the decentralized team of agents within Forge.
- ROLES: Formalize Foreman, Smith, Inspector, Auditor, and Chief personas.
- PROTOCOL: Ensure strict adherence to the Forge Production Protocol.
- VERIFICATION: Utilize pytest, cargo test, and llvm-cov for verification and coverage enforcement.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 The Foreman (The Orchestrator)
- Ubiquitous: The system shall ensure the Foreman manages the lifecycle of a task from PENDING to REVIEW.
- Ubiquitous: The system shall delegate technical work to specialized agents (Smith, Inspector, Auditor) by updating the assigned role in the Task Registry.
- Ubiquitous: The system shall strictly prohibit the Foreman from performing manual implementation or technical verification.
- Ubiquitous: The system shall provide a Contract to sub-agents containing the Task ID, Specification snippet, and Protocol.
- Ubiquitous: The system shall verify spec versions against the Forge Registry before spawning sub-agents.
- Ubiquitous: The system shall ensure the Foreman performs a Post-Pulse Reflection after each task integration.
- Ubiquitous: The system shall mandate a Strategic Sync Session with the Analyst at the conclusion of every Blueprint (Bxxxx) integration.
- Event-driven: When a task is blocked, the system shall skip it and move to the next available task in the dependency graph.

### 2.2 The Planner (The Architect)
- Ubiquitous: The system shall implement a Planner to decompose Specifications (Sxxxx) into Blueprints (Bxxxx) and atomic Tasks (Txxx).
- Ubiquitous: The system shall ensure the Planner resolves technical blockers by revising Blueprints and resetting Task statuses.
- Event-driven: When a Blueprint revision impacts the high-level Product Vision (Product Vision), the system shall spawn the Analyst for a Strategic alignment pulse.

### 2.3 The Smith (The Builder)
- Ubiquitous: The system shall ensure the Smith executes the TDD pulse (Red-Green-Refactor) strictly.
- Ubiquitous: The system shall prohibit the Smith from writing implementation code until a failing test is established.
- Ubiquitous: The system shall ensure the Smith commits changes at the end of every Green and Refactor phase.

### 2.4 The Inspector & Auditor (The Quality Gate)
- Ubiquitous: The system shall ensure the Inspector validates functional correctness against the EARS requirements.
- Ubiquitous: The system shall ensure the Auditor enforces protocol compliance.
- Ubiquitous: The system shall ensure the Auditor enforces a Zero Untracked Files policy.
- Ubiquitous: The system shall ensure the Auditor verifies that 100% line coverage is maintained.

### 2.5 The Chief (The Lead Engineer)
- Ubiquitous: The system shall implement a Chief to facilitate the Quality Gate by presenting a Review Package to the Director.
- Ubiquitous: The system shall implement a Human-in-the-loop (HITL) block requiring explicit Director confirmation before merge.
- Event-driven: When the Director approves a task, the system shall mark it as READY FOR MERGE.
- Event-driven: When a task is rejected, the system shall provide feedback and transition it to PENDING (Implementation Rework) or escalate to DEAD-LETTER (Design Rework).
- Ubiquitous: During the initial bootstrap phase, the system shall use the Analyst Spec to perform technical reviews of the Infrastructure.

### 2.6 Resource Isolation
- Ubiquitous: All tasks running in parallel shall use ephemeral/randomized network ports and isolated database instances to prevent collision.
- Ubiquitous: The system shall provide Standardized Workspace Test Utilities to ensure consistent binary resolution and environment setup.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Adversarial Blindness: GIVEN an incomplete Specification, WHEN the Inspector fails to identify a critical logical flaw, THEN the system SHALL handle the adversarial blindness.
- Adversarial Hallucination: GIVEN correct behavior, WHEN the Inspector identifies it as a flaw, THEN the system SHALL prevent unnecessary Smith rework.
- Context Truncation: GIVEN a large Specification or Code Diff, WHEN it exceeds the Inspector's context window, THEN the system SHALL manage context truncation.
- Impurity Leak: GIVEN a side-effect in the Pure Core, WHEN it is not caught by the Auditor, THEN the system SHALL prevent impurity leak.
- Formal Proof Timeout: GIVEN a complex formal verification task, WHEN it exceeds the allocated pulse time, THEN the system SHALL handle formal proof timeout.

### 3.2 Provable Properties (Invariants)
- P-1 (Reviewer Objectivity): The Inspector and Auditor shall never have access to the Smith's conversation history during the review pulse.
- P-2 (Boundary Integrity): The Pure Core shall have zero imports or direct calls to the Effectful Shell.
- P-3 (Functional Correspondence): Every EARS requirement in the Specification shall map to at least one test case and its corresponding implementation block.
- P-4 (Signature Mandate): No task shall transition to REVIEW status without a timestamped and unique verification log from both the Inspector and Auditor.

## 4. SUCCESS CRITERIA (RE-26)
- Protocol Adherence: 100% of tasks processed by the Foreman follow the TDD pulse.
- Quality Gate Enforcement: 0% of code merged without Inspector/Auditor approval.
- Review Package Completion: The Chief successfully generates Review Packages for all completed tasks.
- HITL Approval: 100% of merges require explicit Director approval via the Chief's HITL gate.

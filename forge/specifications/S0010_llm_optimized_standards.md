# S0010: LLM-OPTIMIZED SOURCE STANDARDS (THE SCALPEL)
Status: VERIFIED

## 1. STATEMENT OF INTENT
As the Forge matures toward Level 4 Autonomy, the complexity and size of source files have begun to exceed the optimal context handling of LLM agents. This specification mandates a "Scalpel" approach to software manufacturing, where architectural modularity and cognitive capacity thresholds are strictly enforced to ensure that agents can reason about, modify, and verify code with 100% accuracy.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 Lifecycle-Wide Modularity (The Scalpel)
- Ubiquitous: The system shall enforce Cognitive Capacity Thresholds across the entire manufacturing lifecycle including Planning, Implementation, and Review.
- Ubiquitous: All source code and documentation artifacts shall be optimized for atomic LLM reasoning and verification.
- Ubiquitous: The system shall enforce the Machine-First Documentation Protocol for all Specifications and Blueprints.
- Ubiquitous: The Machine-First Documentation Protocol shall prohibit the use of aesthetic markdown formatting like bolding or italics.
- Ubiquitous: The Machine-First Documentation Protocol shall require all narrative text to be written as concise, declarative bullet points or KEY: Value pairs.

### 2.2 Planning Standards (The Planner)
- Ubiquitous: The Planner shall decompose Blueprints into Tasks whose implementation is expected to remain within "Cognitive Capacity Thresholds."
- Ubiquitous: The Planner shall explicitly define the modular architecture in the Technical Design section of every Blueprint (RE-32).

### 2.3 Implementation Standards (The Smith)
- Ubiquitous: The Smith shall implement code using the best approved practices of the target stack by prioritizing Targeted Modularity and Single Responsibility (SRP).
- Ubiquitous: The Smith shall prioritize decomposition of any file or module that exceeds the cognitive threshold for atomic verification.

### 2.4 Verification Standards (The Auditor & Inspector)
- Ubiquitous: The Auditor shall verify adherence to SCALPEL standards as a mandatory part of the Quality Gate.
- Ubiquitous: The Auditor and The Inspector shall verify that the implementation adheres to the modular design defined in the Blueprint.
- Event-driven: When an implementation violates SCALPEL standards, the system shall fail the Quality Gate and mandate a Refactor pulse.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- GIVEN a complex algorithm that cannot be easily split, WHEN the cognitive threshold is exceeded, THEN the system shall require The Smith to justify the "Pragmatic Exclusion" in the source code.
- GIVEN a large generated file, WHEN it is scanned by the Auditor, THEN the system shall ignore files containing the `@generated` marker.

### 3.2 Provable Properties (Invariants)
- P-1 (Granularity): Every source file can be mapped back to a specific architectural module or requirement.
- P-2 (Traceability): No file shall grow beyond the cognitive capacity of the facility's LLM personas without being flagged for decomposition.

## 4. SUCCESS CRITERIA
- 100% of non-generated source files in the project adhere to SCALPEL standards.
- The `work.rs`, `tools.rs`, and `workspace.rs` files are refactored into modular components.
- The Auditor autonomously rejects any PR that violates cognitive capacity thresholds.

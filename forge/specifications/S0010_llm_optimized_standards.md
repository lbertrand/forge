# S0010: LLM-OPTIMIZED SOURCE STANDARDS (THE SCALPEL)
Status: APPROVED

## 1. STATEMENT OF INTENT
As the Forge matures toward Level 4 Autonomy, the complexity and size of source files have begun to exceed the optimal context handling of LLM agents (The Smith). This specification mandates a "Scalpel" approach to software manufacturing, where architectural modularity and file size constraints are strictly enforced to ensure that agents can reason about, modify, and verify code with 100% accuracy.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 File Size Constraints
- Ubiquitous: The system shall enforce a Maximum File Size of 300 lines for all source files in the `Pure Core`.
- Ubiquitous: The system shall enforce a Maximum File Size of 500 lines for all source files in the `Effectful Shell`.
- Ubiquitous: The system shall mandate that any file exceeding these limits be decomposed into a sub-module or a collection of smaller, targeted files.

### 2.2 Modular Decomposition
- Ubiquitous: The system shall prioritize "Flat and Deep" directory structures over "Tall and Shallow" files.
- Ubiquitous: The system shall use Rust's module system (`mod.rs` or directory-based modules) to encapsulate logic into atomic units (e.g., `governor/logic.rs`, `governor/orchestration.rs`, `governor/logs.rs` instead of a single `work.rs`).
- Ubiquitous: The system shall ensure that each source file has a Single Responsibility (SRP), focused on a specific EARS requirement or a small set of related requirements.

### 2.3 LLM-Friendly Navigation
- Ubiquitous: The system shall mandate the use of `todo!` placeholders or explicit "Omission Markers" during the Red phase to keep context small.
- Ubiquitous: The system shall ensure every module includes a brief header comment summarizing its responsibility and its relationship to the Specification (Sxxxx).

### 2.4 Automated Enforcement (The Auditor)
- Ubiquitous: The system shall provide a `file_size_check` tool in The Furnace to detect files exceeding the mandated limits.
- Event-driven: When the Auditor performs a protocol check, the system shall fail any task that introduces or expands a file beyond the SCALPEL limits without a "Pragmatic Exclusion" justification.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- **GIVEN** a complex algorithm that cannot be easily split **WHEN** the file size exceeds 300 lines **THEN** the Smith shall justify the "Pragmatic Exclusion" in the source code, and the Auditor shall flag it for Chief review.
- **GIVEN** a large generated file (e.g., protobuf or mock) **WHEN** scanned by the Auditor **THEN** the system shall ignore files containing the `@generated` marker.

### 3.2 Provable Properties (Invariants)
- **P-1 (Granularity):** The average file size across the `crates/` workspace shall remain below 200 lines.
- **P-2 (Traceability):** Every file can be mapped back to at least one specific EARS requirement.

## 4. SUCCESS CRITERIA
- 100% of non-generated source files in the project adhere to the SCALPEL limits.
- The `work.rs` (Governor) and `tools.rs` (Furnace) files are successfully refactored into modular components.
- The Auditor autonomously rejects any PR that violates file size constraints.

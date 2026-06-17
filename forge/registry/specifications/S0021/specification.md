# S0021: Facility Optimization & Asset Reorganization

## 1. STATEMENT OF INTENT
- INTENT: Streamline the facility's instructional context by consolidating philosophy, mandates, and personas into an agnostic "Semantic Facility" hierarchy.
- SCOPE: Covers the reorganization of `forge/` assets, root `GEMINI.md`/`AGENTS.md` symlinking, refactoring of persona files, and simplification of the `forge-cli` prompt generation.
- GOAL: Reduce token usage per pulse by 30% and ensure zero-friction updates to facility mandates without requiring manual CLI skills reloads.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Context Management
- Ubiquitous: The system SHALL automatically load the facility philosophy and mandates via root `GEMINI.md` and `AGENTS.md` symlinks.
- Ubiquitous: The system SHALL use standard, prefix-less paths inside `facility.md` to reference mandates and personas.
- Unwanted: If a persona file contains redundant philosophy blocks from `facility.md`, the system SHALL reject it during industrial audit.

### 2.2 Prompt Generation
- Event-driven: When spawning an agent, the CLI SHALL NOT inject `protocol.md` or `FORGE.md` as explicit prompt arguments.
- State-driven: While generating a prompt, the CLI SHALL only include the specific persona procedure as a file reference.

### 2.3 Bootstrap & Evolution
- Ubiquitous: The `forge init` and `forge update` commands SHALL correctly manage the `forge/assets/` directory hierarchy.
- Ubiquitous: The `forge update` command SHALL ensure root `GEMINI.md` and `AGENTS.md` are valid symlinks to `forge/assets/facility.md`.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- [Symlink Failure]: GIVEN a filesystem that does not support symlinks WHEN `forge update` is run THEN the system SHALL fallback to copying the `facility.md` content to `GEMINI.md`.
- [Persona Redundancy]: GIVEN a persona file with a legacy "CORE ENGINEERING PHILOSOPHY" block WHEN an agent pulse starts THEN the agent SHALL prioritize the version in `facility.md`.

### 3.2 Provable Properties (Invariants)
- P-1 (Truth Centrality): `forge/assets/facility.md` remains the only authoritative source for facility philosophy.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Converting personas to a formal MCP Skill package (deferred).
- Non-Goal: Changing the `furnace` tool implementation (only changing how agents are instructed to use them).

### 4.2 Technical Constraints (RE-35)
- [Symlinks]: Uses `std::os::unix::fs::symlink` with fallback to `fs::copy`.

### 4.3 Architectural Rationale
- Selected Approach: Semantic Facility (Markdown-driven hierarchy).
- Alternatives Considered: MCP Skill Packaging (discarded due to `reload` friction).
- Expected Consequences: Agents must be instructed to "lazy load" the protocol only when needed.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- Root `GEMINI.md` and `AGENTS.md` are symlinks to `forge/assets/facility.md`.
- `forge-cli` tests pass with simplified prompt generation logic.
- Personas are refactored to be purely procedural.
- `forge init` and `forge update` correctly populate the new hierarchy.

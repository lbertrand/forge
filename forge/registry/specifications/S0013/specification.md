# S0013: GRAPH-ENHANCED CODE DISCOVERY (FORGEGRAPH)

## 1. STATEMENT OF INTENT
- INTENT: Minimize the "Exploration Tax" (tokens and turns spent on broad codebase scans) by providing a pre-indexed, semantic, and relational map of the codebase.
- COVERAGE_INTEGRATION: Transform test coverage from a terminal report into a symbol-level graph property to guide Smith agents during the TDD Pulse.
- GOAL: Leverage relational mapping and semantic search to allow agents to "teleport" to relevant code rather than "crawling" via `grep`.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Graph Ingestion & Mapping
- Ubiquitous: The ForgeGraph SHALL use a polyglot Tree-Sitter engine to extract symbols and relationships.
- Ubiquitous: The ForgeGraph SHALL support Rust, TypeScript, Python, and Java at minimum.
- Ubiquitous: The ForgeGraph SHALL maintain a unique `graph.db` in the environment's runtime directory (`forge/.runtime/graph.db`).
- Ubiquitous: The ForgeGraph SHALL identify modified files via Git or file hashes and update the index incrementally via the `graph_sync` tool.

### 2.2 Semantic & Relational Search
- Ubiquitous: The ForgeGraph SHALL generate local vector embeddings for all extracted docstrings and symbol names.
- Ubiquitous: The ForgeGraph SHALL return the top-K relevant symbols ranked by cosine similarity for natural language queries.
- Ubiquitous: The ForgeGraph SHALL return a structured context bundle containing the definition, callers, callees, and implementation links for a specific symbol.
- Ubiquitous: The ForgeGraph SHALL calculate the transitive closure of all affected modules across the dependency graph for a symbol path.

### 2.3 Coverage & Test Intelligence
- Ubiquitous: The ForgeGraph SHALL ingest standardized coverage reports (LCOV/JSON) and map hits to specific Tree-Sitter symbol nodes.
- Ubiquitous: The ForgeGraph SHALL return precise missing line ranges and uncovered branches for a symbol or file via the `coverage_gaps` tool.
- Ubiquitous: The ForgeGraph SHALL cross-reference coverage hits with the call graph to identify which tests exercise a specific symbol (`test_mapping`).

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Workspace Isolation: GIVEN Task T01 (Branch A) and Task T02 (Branch B) are active, WHEN Agent T01 queries `graph_context`, THEN ForgeGraph SHALL return Branch A state only.
- Framework DI Mapping: GIVEN a Java project using Spring, WHEN Agent queries `graph_context` for a `@Service`, THEN ForgeGraph SHALL resolve implementation classes via Dependency Injection mapping.
- Symbol-Level Gaps: GIVEN a symbol with 80% coverage, WHEN Smith queries `coverage_gaps`, THEN ForgeGraph SHALL return the exact Tree-Sitter node path (e.g., "match branch at line 104") that is missing verification.
- Regression Impact: GIVEN a regression in symbol `X`, WHEN Agent queries `test_mapping`, THEN ForgeGraph SHALL return the minimal set of tests that exercise `X`.

### 3.2 Provable Properties (Invariants)
- P-1 (Isolation): Graph queries from a task pulse MUST NOT return symbols or relationships that exist only in parallel task branches.
- P-2 (Consistency): The graph database state MUST match the disk state after a successful `graph_sync`.
- P-3 (Semantic Integrity): Cosine similarity for semantic search MUST be computed using local models to ensure data privacy and offline capability.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Real-time "IDE-like" syntax highlighting or auto-completion (The graph is for architectural and relational discovery).
- Non-Goal: Replacement for standard compilers or build tools (The graph consumes artifacts, it does not produce them).
- Non-Goal: Multi-repo cross-indexing (The scope is strictly limited to the current facility workspace).

### 4.2 Technical Deviations (Technology Stack)
- **Storage:** SQLite with `FTS5` (Full-Text Search) and custom relational schema for graph edges.
- **Parser:** `tree-sitter` (Polyglot structural analysis).
- **Embeddings:** `fastembed-rs` (Local, high-performance CPU-bound embeddings).
- **Coverage Ingestion:** `lcov` parser for line-to-symbol mapping.
### 4.3 Alternative Exploration (Architectural Rationale) (RE-24)
- **Path A: Centralized Graph Storage (Global Runtime):** Storing all task graphs in a single directory outside the worktree.
    - *Discarded:* Risks cache invalidation and increases orchestration complexity.
- **Path B: SQLite-based Local Storage (Selected for v1):** Using SQLite + `fastembed-rs` for zero-dependency local storage.
    - *Rationale:* Easiest to implement and verify as a baseline for symbol discovery.
- **Path C: MenteDB Cognitive Graph (Potential v2):** Transitioning to a cognition-aware engine.
    - *Potential:* Salience indexing and belief propagation specifically for AI agent memory.
- **Path D: LanceDB Embedded Vector Store:** Replacing SQLite vector columns with a specialized embedded engine.
    - *Potential:* Optimized for high-performance RAG without requiring a server process.
- **Path E: SurrealDB Multi-Model Unification:** Consolidating Graph, Document, and Vector layers into a single Rust engine.
    - *Potential:* Simplifies the "Truth Chain" by using native graph links instead of relational joins.
- **Path F: SCIP Protocol Alignment:** Adopting the SCIP standard for code indexing.
    - *Potential:* Ensures compatibility with industry-standard code intelligence tools (Sourcegraph).

## 5. SUCCESS CRITERIA
...
- TOKEN_REDUCTION: 30% reduction in `grep_search` usage across standard pulses.
- COVERAGE_VELOCITY: Smith agents spend < 1 turn identifying specific coverage gaps.
- ISOLATION_ACCURACY: 100% isolation verified via parallel pulse integration tests.
- PERFORMANCE: `graph_sync` for a 100k LOC project completes in < 5 seconds.

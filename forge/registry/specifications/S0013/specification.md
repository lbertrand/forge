# S0013: Graph-Enhanced Code Discovery (ForgeGraph)

## 1. STATEMENT OF INTENT
- INTENT: Minimize the "Exploration Tax" by providing a pre-indexed, semantic, and relational map of the codebase.
- SCOPE: Symbol database ingestion and structure, local vector embeddings, callers/callees tracking, and missing line/coverage gaps reporting tools.
- GOAL: Use relational mapping to allow agents to "teleport" to relevant code rather than "crawling" via `grep`.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Graph Ingestion & Mapping
- Ubiquitous: The ForgeGraph SHALL use a polyglot Tree-Sitter engine to extract symbols and relationships.
- Ubiquitous: The system SHALL maintain a `graph.db` in `forge/_runtime/graph.db` using SQLite.

### 2.2 Semantic & Relational Search
- Ubiquitous: The system SHALL generate local vector embeddings for symbol names and docstrings.
- Ubiquitous: The system SHALL return a structured context bundle (definition, callers, callees) for a specific symbol.

### 2.3 Coverage Intelligence
- Ubiquitous: The system SHALL ingest standardized coverage reports (LCOV) and map them to symbol nodes.
- Ubiquitous: The system SHALL return precise missing line ranges and uncovered branches via the `coverage_gaps` tool.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Workspace Isolation: GIVEN multiple active branches, WHEN a query is made, THEN ForgeGraph SHALL return state for the current branch only.
- Consistency: GIVEN a successful `graph_sync`, THEN the DB state MUST match the disk state.

### 3.2 Provable Properties (Invariants)
- P-1 (Synchronicity): The SQLite graph DB MUST be in sync with the current Git commit state of the active workspace.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Storing or tracking historical changes of symbols across commits in the database (focused on current state).

### 4.2 Technical Constraints (RE-35)
- `tree-sitter` library: Used for parsing source files.
- `rusqlite`: SQLite client library.

### 4.3 Architectural Rationale
- Selected Approach: SQLite file database under `.runtime` namespace.
- Alternatives Considered:
  - **In-memory Graph:** Rejected because graph re-indexing on every agent spawn is too slow.
- Expected Consequences: Staging and merging requires database rebuilding.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- TOKEN_REDUCTION: 30% reduction in `grep_search` usage across standard pulses.
- PERFORMANCE: `graph_sync` for a 100k LOC project completes in < 5 seconds.

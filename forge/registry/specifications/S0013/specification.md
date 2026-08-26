# S0013: Graph-Enhanced Code Discovery (ForgeGraph)

## 1. STATEMENT OF INTENT
- INTENT: Minimize the "Exploration Tax" by providing a pre-indexed, semantic, and relational map of the codebase.
- SCOPE: Symbol database ingestion and structure, local vector embeddings, callers/callees tracking, and missing line/coverage gaps reporting tools.
- GOAL: Use relational mapping to allow agents to "teleport" to relevant code rather than "crawling" via `grep`.
- CLOSED LOOP (RE-79): Code query / symbol lookup trigger -> Tree-Sitter parsing & SQLite relational graph index -> Context extraction transformation -> Structured symbol bundle & coverage gap display.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Core Capabilities
- Ubiquitous: The ForgeGraph SHALL use a polyglot Tree-Sitter engine to extract symbols and relationships.
- Ubiquitous: The system SHALL maintain a `graph.db` in `forge/_runtime/graph.db` using SQLite.
- Ubiquitous: The system SHALL generate local vector embeddings for symbol names and docstrings.
- Ubiquitous: The system SHALL return a structured context bundle (definition, callers, callees) for a specific symbol.
- Ubiquitous: The system SHALL ingest standardized coverage reports (LCOV) and map them to symbol nodes.
- Ubiquitous: The system SHALL return precise missing line ranges and uncovered branches via the `coverage_gaps` tool.

### 2.2 Operational Lifecycle (RE-80)
- Event-driven: WHEN the graph database is uninitialized or code changes are detected, the system SHALL prompt or trigger graph indexing via `graph_sync`.
- Ubiquitous: The system SHALL provide persistent access via `forge graph` CLI subcommands and MCP tools to inspect index state and query relationships.
- State-driven: WHILE graph indexing is active, the system SHALL report parsing progress and SQLite synchronization health.
- Unwanted: IF parsing fails or SQLite database corruption occurs, the system SHALL report clear diagnostics and rebuild the index from source code.

### 2.3 Observable Presentation / Consumer Interface (RE-79)
- Event-driven: WHEN symbols or coverage gaps are queried, the system SHALL return formatted relational context directly to the requesting agent or terminal view.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Workspace Isolation: GIVEN multiple active branches WHEN a query is made THEN ForgeGraph SHALL return state for the current branch only.
- Consistency: GIVEN a successful `graph_sync` THEN the DB state MUST match the disk state.

### 3.2 Provable Properties (Invariants)
- P-1 (Synchronicity): The SQLite graph DB MUST be in sync with the current Git commit state of the active workspace.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Storing or tracking historical changes of symbols across commits in the database (focused on current state).

### 4.2 Technical Constraints (RE-35)
- `tree-sitter` library: Used for parsing source files.
- `rusqlite`: SQLite client library.

### 4.3 Architectural Rationale
- Selected Approach: SQLite file database under `_runtime` namespace.
- Alternatives Considered: In-memory Graph — Rejected because graph re-indexing on every agent spawn is too slow.
- Expected Consequences: Staging and merging requires database rebuilding.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- TOKEN_REDUCTION: 30% reduction in `grep_search` usage across standard pulses.
- PERFORMANCE: `graph_sync` for a 100k LOC project completes in < 5 seconds.

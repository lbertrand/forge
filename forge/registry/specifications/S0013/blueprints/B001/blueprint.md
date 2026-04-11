# B001: FORGEGRAPH - GRAPH-ENHANCED CODE DISCOVERY

## 1. OBJECTIVE
- INTENT: Implement a pre-indexed, semantic, and relational map of the codebase to minimize "Exploration Tax".
- SCOPE: Polyglot Tree-Sitter extraction, SQLite relational graph, local vector embeddings, LCOV/JSON ingestion, and MCP tool integration.
- GOAL: Allow agents to "teleport" to relevant symbols using relational and semantic queries.

## 2. TECHNICAL DESIGN (RE-49)

### 2.1 Architecture Overview
- **CORE_ENGINE:** Implement `ForgeGraph` using `tree-sitter` for polyglot structural analysis (Rust, TS, Python, Java).
- **STORAGE_SCHEMA:** SQLite relational schema for symbols (functions, classes, modules), relationships (calls, inherits, depends_on), and line/branch coverage data.
- **SEMANTIC_INDEX:** Integrate `fastembed-rs` for CPU-bound local embeddings of docstrings and symbol names.
- **COVERAGE_MAPPING:** A `CoverageMapper` to translate LCOV/JSON ranges into Tree-Sitter node IDs.
- **DATABASE_LOCALITY:** Each environment (Main Repo or Worktree) SHALL maintain its own `forge/.runtime/graph.db`.

### 2.2 Interface Contracts (RE-26)
- `GraphStore::query_symbol(name) -> Result<SymbolContext>`: returns definition, callers, callees.
- `CoverageReader::ingest(path) -> Result<CoverageMap>`: parses LCOV/JSON into symbol-level hits.
- `SourceReader::read_file(path) -> Result<String>`: reads source for Tree-Sitter parsing.

### 2.3 I/O Boundary & Trait Abstractions (RE-51, RE-52)
- SQLite database access: Trait: `GraphStore` | Real impl: `sqlite_store.rs` | Test double: `MockGraphStore`
- Filesystem file reading for Tree-Sitter parsing: Trait: `SourceReader` | Real impl: `fs_reader.rs` | Test double: `MockSourceReader`
- LCOV file ingestion: Trait: `CoverageReader` | Real impl: `lcov_reader.rs` | Test double: `MockCoverageReader`

### 2.4 Provable Properties (Invariants)
- P-1 (Environment Isolation): Graph queries SHALL only return data from the local `forge/.runtime/graph.db` of the current workspace.
- P-2 (Synchronization Consistency): The graph database SHALL match the source code state after a successful `graph_sync`.
- P-3 (Offline Privacy): Semantic search MUST use local models (no external API calls for embedding generation).

### 2.5 Hyrum's Law Awareness
- `graph.db` file location (`forge/.runtime/graph.db`) is observable — callers must not hardcode paths.
- Top-K ranking order for semantic search is observable — do not depend on tie-breaking order.

### 2.6 External Dependencies (RE-32)
- `tree-sitter` + language grammars: new dependency — inclusion in this Blueprint satisfies RE-32.
- `fastembed-rs`: new dependency for local embeddings — inclusion in this Blueprint satisfies RE-32.
- `rusqlite`: new dependency for SQLite — inclusion in this Blueprint satisfies RE-32.

## 3. BDD SCENARIOS (RE-18)

### 3.1 Edge Case Catalog
- **Workspace Isolation:** GIVEN Task T01 and Task T02 worktrees are active, WHEN Agent T01 queries symbols, THEN ForgeGraph SHALL NOT return changes from Task T02.
- **Missing Coverage:** GIVEN a symbol with 0% coverage hits in LCOV, WHEN `graph_coverage_gaps` is called, THEN ForgeGraph SHALL return the exact file/line ranges for the missing nodes.
- **Dirty File Recovery:** GIVEN a file modified during a pulse, WHEN `graph_sync` is executed, THEN the graph SHALL incrementally update only the affected symbols.

## 4. SUCCESS CRITERIA
- RE-49 Compliance: 100% of symbols extracted from Rust and Java source verified.
- Discovery Velocity: Smith agents spend < 1 turn identifying missing coverage paths.
- Performance: `graph_sync` for 100k LOC completes in < 5 seconds.

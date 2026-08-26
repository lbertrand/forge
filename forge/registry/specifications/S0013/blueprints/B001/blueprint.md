# B001: ForgeGraph - Relational Discovery

> Note: Most of this blueprint's tasks (T02-T04, T06-T10) have been deferred (marked DEPRECATED) pending T05's architectural evaluation, which itself depends on S0004 (Anvil)'s engine decision — Rig, if selected, ships its own reusable vector-store abstraction (including SQLite/LanceDB backends) that may substantially change this blueprint's design. Only T05 is currently active. The blueprint will be re-authored by the Planner once both decisions land, rather than resuming the deferred tasks as-is.

## 1. OBJECTIVE
- INTENT: Satisfy S0013 by implementing a pre-indexed, semantic, and relational map of the codebase.
- GOAL: Minimize exploration overhead by indexing symbols (Tree-Sitter), generating local embeddings (fastembed-rs), mapping LCOV coverage, and exposing structured symbol queries.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
A SQLite database (`forge/_runtime/graph.db`) stores nodes and edges representing symbols and their relationships (calls, dependencies). A polyglot `tree-sitter` parser ingests structural details, while `fastembed-rs` generates vector embeddings locally for semantic search. LCOV coverage files are parsed and matched against symbol database entities to discover coverage gaps.

### 2.2 Interface Contracts (RE-29)
- `ForgeGraph`: Engine interface for syncing (`graph_sync`) and querying relationships/coverage.
- `SymbolSearch`: Interface exposing semantic and structural lookup functions.

### 2.3 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- DB Store: Trait: `GraphDatabase` | Real impl: `SqliteGraphDatabase` | Test double: `MockGraphDatabase`
- Parser: Trait: `SourceParser` | Real impl: `TreeSitterParser` | Test double: `MockSourceParser`

### 2.4 Integration, Mounting & Routing Architecture (RE-81, RE-82)
- ForgeGraph Engine Mounting: Mount point: CLI Discovery Engine (`crates/forge-cli/src/commands/graph.rs`) | Route/Command: `forge graph sync`, `forge graph query` | Event/Trigger: Workspace indexing and symbol queries
- MCP Tool Dispatcher Mounting: Mount point: Furnace Tool Registry (`crates/furnace-mcp/src/tools/graph.rs`) | Route/Command: `graph_query`, `symbol_lookup` | Event/Trigger: Agent symbol navigation tool calls

### 2.5 Hyrum's Law Awareness
- SQLite db connections are local to each worktree; parallel processes modifying the db must be synchronized to prevent DB lock exceptions.

### 2.6 External Dependencies (RE-35)
- `tree-sitter`: Code structural parsing.
- `rusqlite`: Local SQLite interaction.
- `fastembed`: Local CPU-bound vector embeddings generation.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- Relational Discovery: GIVEN a function name, WHEN queried, THEN ForgeGraph SHALL return all immediate callers and callees with line ranges.
- Coverage Gap Discovery: GIVEN an untested symbol, WHEN `coverage_gaps` is called, THEN ForgeGraph SHALL identify the precise missing branches.
- Dirty Tree Handling: GIVEN a file modified mid-pulse, WHEN `graph_sync` runs, THEN only the affected symbols SHALL be updated in SQLite.

### 3.2 Provable Properties (Invariants)
- P-1 (Isolation): Queries SHALL only return data from the current workspace's graph database.
- P-2 (Consistency): The SQLite graph DB MUST be in sync with the current Git commit state of the active workspace after `graph_sync`.
- P-3 (Privacy): Semantic embeddings MUST be generated locally without external API calls.

## 4. SUCCESS CRITERIA
- Sync Speed: `graph_sync` completes in < 5 seconds for a 100k LOC codebase.
- Search Accuracy: 100% of defined symbols are queryable by direct reference and semantic meaning.

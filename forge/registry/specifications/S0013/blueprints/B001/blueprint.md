# B001: FORGEGRAPH - RELATIONAL DISCOVERY

## 1. OBJECTIVE
Implement a pre-indexed, semantic, and relational map of the codebase to minimize "Exploration Tax" and allow agents to "teleport" to relevant symbols.

## 2. TECHNICAL DESIGN

### 2.1 ForgeGraph Engine (Phased Slices)
1. **Persistence Layer:** SQLite schema defining `symbols` (nodes), `relationships` (edges: calls, depends), and `coverage`.
2. **Structural Layer:** `tree-sitter` ingestion engine. Initial baseline for Rust symbols (functions, structs, modules).
3. **Semantic Layer:** `fastembed-rs` integration for CPU-bound local vector search over symbol names and docstrings.
4. **Intelligence Layer:** `LCOV` ingestion and mapping logic to identify untested code paths at the symbol level.

### 2.2 Database Locality
Each environment (Main Repo or Worktree) SHALL maintain a private `forge/.runtime/graph.db` to ensure isolation during implementation pulses.

### 2.3 Provable Properties (Invariants)
- P-1 (Isolation): Queries SHALL only return data from the current workspace's graph database.
- P-2 (Consistency): The graph database state MUST match the source disk state after a `graph_sync`.
- P-3 (Privacy): Semantic embeddings MUST be generated locally (no external API calls).

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- **Relational Discovery:** GIVEN a function name, WHEN queried, THEN ForgeGraph SHALL return all immediate callers and callees with line ranges.
- **Coverage Gap Discovery:** GIVEN an untested symbol, WHEN `coverage_gaps` is called, THEN ForgeGraph SHALL identify the precise missing branches.
- **Dirty Tree Handling:** GIVEN a file modified mid-pulse, WHEN `graph_sync` runs, THEN only the affected symbols SHALL be updated in SQLite.

## 4. SUCCESS CRITERIA
- Performance: `graph_sync` for a 100k LOC project completes in < 5 seconds.
- Efficiency: 30% reduction in `grep_search` usage across standard pulses.

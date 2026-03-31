# B0014: FORGEGRAPH - GRAPH-ENHANCED CODE DISCOVERY

## 1. STATEMENT OF INTENT
- INTENT: Implement a pre-indexed, semantic, and relational map of codebase to minimize "Exploration Tax".
- SCOPE: Polyglot Tree-Sitter extraction, SQLite relational graph, local vector embeddings, and MCP tool integration.

## 2. ARCHITECTURAL ALIGNMENT
- SPECIFICATION: S0014
- COMPONENTS: `forge-core`, `the-furnace` (MCP Tools), `forge-cli` (Agent Assets)

## 3. IMPLEMENTATION STRATEGY
- CORE_ENGINE: Implement `ForgeGraph` with Tree-Sitter support (Rust, TS, Python, Java) in `forge-core`.
- STORAGE_SCHEMA: Develop SQLite relational schema for symbols and relationships.
- SEMANTIC_INDEX: Integrate local vector embeddings for `graph_search`.
- MCP_INTEGRATION: Expose 12-tool suite in `the-furnace` with `FORGE_TASK_ID` routing.
- SYNC_HOOKS: Implement Dirty-Marking and Batch Sync for zero-overhead re-indexing.
- AGENT_EVOLUTION: Update agent asset mandates and directives to prioritize ForgeGraph.

## 4. ACCEPTANCE CRITERIA
- AC-1: Successful extraction of symbols and relationships from Rust and Java source.
- AC-2: Semantic query for "authentication" returns relevant login logic in <100ms.
- AC-3: 100% isolation between parallel task worktrees (No graph contamination).
- AC-4: Total "Exploration turns" for Smith task reduced by >25% (Audit Log verification).

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0014-T01 | ForgeGraph Engine: Polyglot Tree-Sitter & SQLite Core | READY |
| B0014-T02 | The Furnace: ForgeGraph MCP Tool Integration | PENDING |
| B0014-T03 | Agent Evolution: ForgeGraph Mandates & Directives | PENDING |

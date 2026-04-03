# S0014: GRAPH-ENHANCED CODE DISCOVERY (FORGEGRAPH)

## 1. STATEMENT OF INTENT
- INTENT: Minimize the "Exploration Tax" (tokens and turns spent on broad codebase scans) by providing a pre-indexed, semantic, and relational map of the codebase.
- COVERAGE_INTEGRATION: Transform test coverage from a terminal report into a symbol-level graph property to guide Smith agents during the TDD Pulse.
- SCOPE: Implementation of a local knowledge graph within `the-furnace` MCP server, utilizing Tree-Sitter for structural analysis, local embeddings for semantic search, and LCOV/JSON ingestion for coverage mapping.

## 2. FUNCTIONAL REQUIREMENTS (EARS)
- Ubiquitous: The ForgeGraph SHALL use a polyglot Tree-Sitter engine to extract symbols and relationships.
- Ubiquitous: The ForgeGraph SHALL support Rust, TypeScript, Python, and Java at minimum.
- Ubiquitous: The ForgeGraph SHALL maintain a unique `graph.db` for each active task workspace in `forge/.runtime/workspaces/<task_id>/.forge/graph.db`.
- Ubiquitous: The ForgeGraph SHALL identify modified files via Git or file hashes and update the index incrementally via the `graph_sync` tool.
- Ubiquitous: The ForgeGraph SHALL generate local vector embeddings for all extracted docstrings and symbol names.
- Ubiquitous: The ForgeGraph SHALL return the top-K relevant symbols ranked by cosine similarity for natural language queries.
- Ubiquitous: The ForgeGraph SHALL return a structured context bundle containing the definition, callers, callees, and implementation links for a specific symbol.
- Ubiquitous: The ForgeGraph SHALL calculate the transitive closure of all affected modules across the dependency graph for a symbol path.
- Ubiquitous: The ForgeGraph SHALL ingest standardized coverage reports (LCOV/JSON) and map hits to specific Tree-Sitter symbol nodes.
- Ubiquitous: The ForgeGraph SHALL return precise missing line ranges and uncovered branches for a symbol or file via the `coverage_gaps` tool.
- Ubiquitous: The ForgeGraph SHALL cross-reference coverage hits with the call graph to identify which tests exercise a specific symbol (`test_mapping`).

## 3. ARCHITECTURAL COMPONENTS
- POLYGLOT_RESOLVER: Plugin-based architecture for Tree-Sitter grammars with framework-specific "Magic Edge" support (e.g., Spring DI, Axum Routes).
- COVERAGE_MAPPER: Component that translates raw line-level coverage into symbol-level metadata.
- MCP_TOOLS: Suite of 14 tools (context, search, callers, callees, impact, node, hierarchy, path, dead_code, cycles, files, status, coverage_gaps, test_mapping).
- SYNC_MECHANISM: Dirty-Marking (RE-8) and Deferred Auto-Sync (RE-9) for zero-overhead background processing.
- ROUTING: Automatic database selection based on the current `FORGE_TASK_ID`.

## 4. AGENT STEERING MANDATES
- DISCOVERY_HIERARCHY: All Agents SHALL prioritize ForgeGraph tools over `grep_search` or `glob`.
- SESSION_PREP: All Agents SHALL execute `graph_sync --quiet` during session initialization and termination.
- COVERAGE_PULSE: The Smith SHALL execute `coverage_sync` after every GREEN phase to update the graph's view of the implementation state.
- TARGETED_REPAIR: If coverage is below 95%, Smith SHALL use `coverage_gaps` to identify the precise logic path requiring a new BDD scenario.

## 5. INTEGRATION SCENARIOS (BDD)
- GIVEN Task T01 (Branch A) and Task T02 (Branch B) are active WHEN Agent T01 queries `graph_context` THEN ForgeGraph returns Branch A state only.
- GIVEN a Java project using Spring WHEN Agent queries `graph_context` for a `@Service` THEN ForgeGraph resolves implementation classes via Dependency Injection mapping.
- GIVEN a symbol with 80% coverage WHEN Smith queries `coverage_gaps` THEN ForgeGraph returns the exact Tree-Sitter node path (e.g., "match branch at line 104") that is missing verification.
- GIVEN a regression in symbol `X` WHEN Agent queries `test_mapping` THEN ForgeGraph returns the minimal set of tests that exercise `X`.

## 6. SUCCESS METRICS
- TOKEN_REDUCTION: 30% reduction in `grep_search` usage.
- COVERAGE_VELOCITY: 40% reduction in turns spent "hunting" for missing coverage lines.
- TURN_REDUCTION: 25% reduction in total task turns.
- ISOLATION_ACCURACY: 100% isolation between parallel task indices.

# S0010: TOON FORMAT INTEGRATION

## 1. STATEMENT OF INTENT
- INTENT: Transition the Forge Registry from JSON to TOON (Token-Oriented Object Notation) as the exclusive Primary Source of Truth for structured state.
- SCOPE: One-off migration of Registry JSON artifacts (Manifest, Blueprint Manifests, and Tasks). Markdown files (Specifications and Blueprints) are out of scope.
- GOAL: Optimize token usage and improve human/LLM readability of the Registry through a clean, one-time transition.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 Core TOON Support
- Ubiquitous: The system shall use the `toon-format` crate for all Registry serialization and deserialization.
- Ubiquitous: The system shall treat `.toon` files as the exclusive Primary Source of Truth for Registry state.

### 2.2 One-Off Transition
- Event-driven: When the transition is initiated, the system (via a one-off utility or agent task) shall convert all `.json` files in the Registry to `.toon` format.
- Ubiquitous: The transition process shall verify semantic parity (lossless round-trip) for all converted files.
- Ubiquitous: After successful conversion and verification, the source `.json` files shall be deleted.

### 2.3 Exclusive TOON Operation
- Ubiquitous: All core facility commands (status, work, sync, etc.) shall be updated to read from and write to `.toon` files exclusively.
- Ubiquitous: The core Forge source code shall not contain permanent logic for JSON-to-TOON migration.

### 2.4 TOON-Logic Schema Registry
- Ubiquitous: The system shall maintain a `forge/assets/definitions/` directory containing the logical structural definitions of all Registry objects.
- Ubiquitous: The Furnace (MCP) shall use these definitions to enforce structural integrity during tool calls, providing immediate feedback to agents.
- Ubiquitous: These definitions shall serve as the "Source of Truth" for agent reasoning about TOON object structures.

### 2.5 Agent Communication
- Ubiquitous: All task context and pulse states shall be transmitted in TOON format.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- Conversion Parity: GIVEN a complex Task JSON, WHEN it is converted to TOON, THEN the deserialized TOON object must match the original JSON object.
- Missing Manifest: GIVEN a Registry with no `manifest.toon`, WHEN a command is executed, THEN the system SHALL fail with a clear "Missing Registry" error (ignoring any existing `manifest.json`).

### 3.2 Provable Properties (Invariants)
- P-1 (Exclusive Source): No Registry state shall be loaded from or persisted to JSON files after the transition is complete.
- P-2 (Data Integrity): The transition must not result in the loss of any field, type, or value from the original Registry.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Migration of Markdown files (Specifications, Blueprints) — explicitly excluded per the SCOPE statement in Section 1; only Registry JSON artifacts (Manifest, Blueprint Manifests, Tasks) were in scope.
- Non-Goal: Permanent JSON-to-TOON migration logic embedded in core source (Section 2.3) — conversion was to be performed by a temporary, standalone utility outside `forge-core`/`forge-cli` (blueprint B001 §2.1, "TRANSITION UTILITY").
- Non-Goal (retroactive): Full purge of JSON support from `forge-core` (T12, "Phase-out JSON support and purge dependencies from forge-core") — this task was never executed; it was marked DEPRECATED and superseded by T13's full reversal back to JSON-exclusive I/O.

### 4.2 Technical Constraints (RE-35)
- `toon-format` crate: added to the workspace to provide native Rust TOON encoding/decoding (T01; blueprint B001 §2.1, §2.3). Fully removed from the dependency tree following the T13 reversal.
- `serde`: universal data model dependency shared across JSON and TOON representations (blueprint B001 §2.3).
- `serde_json`: originally targeted for removal from `forge-core`'s Registry modules (T12), but retained as the sole serialization dependency following the T13 reversal to JSON-exclusive I/O.
- `forge/assets/definitions/`: TOON-Logic structural definitions directory for Registry objects, used by the Furnace (MCP) to validate write-tool input (Section 2.4; T07). Superseded by the JSON Schema definitions in `forge/assets/schemas/` under S0014.

### 4.3 Architectural Rationale
- Selected Approach: Dual-format transitional support — `forge-core` Registry I/O was made to transparently read both JSON and TOON, preferring TOON for new writes, as an interim step before a planned exclusive-TOON cutover (T08–T11; Section 2.3).
- Alternatives Considered: A direct one-off "big bang" cutover — convert all JSON to TOON via a temporary utility and immediately delete the JSON originals, with no dual-format interim (original intent of Section 2.2; blueprint B001 §2.1 "TRANSITION UTILITY"; tasks T03/T04). This was the original plan but was abandoned before completion: T02 was decomposed into the dual-format atomic tasks T08, T09, T10, and T03/T04 were marked DEPRECATED.
- Expected Consequences: The exclusive-TOON end state (T05, T06, T12) was never reached — all three were marked DEPRECATED. T13 fully reversed the dual-format work, removing TOON dependencies and logic and restoring JSON as the sole Registry format (see Section 6 and Section 5 below).

## 5. TECHNICAL DEVIATIONS
- DEVIATION: The TOON-exclusive Registry transition described in Section 1 (Statement of Intent) and Section 2 (Functional Requirements) was not completed as originally designed. The facility instead passed through an adopted-then-reverted lifecycle.
- Phase 1 (Adopted): Dual-format JSON/TOON support was implemented and verified — `forge-core` Registry I/O (T08), Furnace/MCP registry tools (T09), `forge-cli` commands (T10), and end-to-end dual-format facility operation (T11), all COMPLETED. TOON was operational and preferred for new Registry writes during this period.
- Phase 2 (Reversed): T13, "Purge TOON dependencies and restore JSON-exclusive registry I/O" (COMPLETED), reversed the transition in full — removing all TOON-related dependencies and logic and restoring JSON as the sole Registry format.
- Abandoned Path: The tasks that would have completed the original TOON-exclusive plan were all marked DEPRECATED and never executed to completion: T02 (Registry data structure updates — decomposed into T08–T10), T03 (transition utility), T04 (migration execution), T05 (exclusive-TOON refactor of core commands), T06 (stability/token-savings verification), T07 (TOON-Logic Schema Registry and Furnace integration), and T12 (JSON phase-out/purge).
- Stated Rationale: T13.md contains only its single EARS requirement — "The system SHALL remove all TOON-related dependencies and logic, restoring JSON as the sole Registry format." — with no BDD scenarios and no accompanying explanation of why the reversal was undertaken.
- Successor Spec: S0014 (JSON Schema Governance & Partial Patching) formalizes the JSON-exclusive direction going forward — mandating `serde_json` for all serialization (S0014 §2.1), canonical JSON Schema validation via `jsonschema` (§2.2, §4.2), and RFC 6902 partial patching (§2.3, §4.2). S0014's specification text does not itself reference TOON or restate a rationale for abandoning it; it documents only the JSON-based governance model that supersedes this spec.
- Unresolved / Not Stated: The specific technical or operational reason for reverting from TOON to JSON-exclusive (e.g., tooling friction, ecosystem support, whether the token-efficiency goal in Section 2 was or was not realized) is not documented in any source file reviewed — T13.md, the S0014 specification, or the manifest.json entry for S0010. This is a genuine gap in the historical record and should not be inferred or fabricated.

## 6. SUCCESS CRITERIA
- Clean Transition: All `.json` files in `forge/registry/` are replaced by `.toon` files.
- Core Purity: The `forge-core` and `forge-cli` crates operate natively with TOON and contain no migration-specific code.
- Token Efficiency: Registry context size is reduced by >=30% compared to JSON.

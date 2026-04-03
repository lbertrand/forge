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

## 4. SUCCESS CRITERIA
- Clean Transition: All `.json` files in `forge/registry/` are replaced by `.toon` files.
- Core Purity: The `forge-core` and `forge-cli` crates operate natively with TOON and contain no migration-specific code.
- Token Efficiency: Registry context size is reduced by >=30% compared to JSON.

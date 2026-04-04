# S0014: JSON SCHEMA GOVERNANCE & PARTIAL PATCHING

## 1. STATEMENT OF INTENT
- INTENT: Formalize Registry structure via JSON Schema and optimize state management through atomic partial updates.
- SCOPE: Canonical JSON schemas, validation gates, and support for JSON-Patch-like atomic operations.
- GOAL: Leverage JSON readability, ensure integrity via formal validation, and optimize agent throughput with atomic updates.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 JSON Governance
- Ubiquitous: The system shall use standard `serde_json` for all Registry serialization/deserialization.
- Ubiquitous: The system shall treat `.json` files as the exclusive Primary Source of Truth for Registry state.

### 2.2 Schema Enforcement
- Event-driven: Before any `registry::write_*` or `registry::patch_*` operation, the system shall validate the (resulting) object against the corresponding JSON Schema definition.
- Ubiquitous: The `forge/assets/schemas/` directory shall contain canonical JSON Schema definitions.

### 2.3 Partial State Updates (Patching)
- Ubiquitous: The system shall support atomic partial updates (Patches) to Registry files.
- Event-driven: When a patch operation is requested, the system shall apply it atomically to the target file.
- Ubiquitous: Agents shall be provided with MCP tools (e.g., `patch_task`, `patch_manifest`) that perform granular state modifications.

### 2.4 Cleanup
- Ubiquitous: The system shall purge all dual-format/migration logic (TOON) from the core codebase.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Provable Properties
- P-1 (Strict Schema): All Registry files MUST validate against their respective canonical JSON Schemas.
- P-2 (Atomicity): All partial updates must be atomic. If validation fails, the Registry remains in its original, consistent state.

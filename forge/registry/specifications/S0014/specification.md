# S0014: JSON SCHEMA GOVERNANCE & PARTIAL PATCHING

## 1. STATEMENT OF INTENT
- INTENT: Formalize Registry structure via JSON Schema and optimize state management through atomic partial updates.
- SCOPE: Registry JSON artifacts (Manifest, Tasks), Runtime state (Pulse States, Crisis Reports), and validation gates. Audit logs remain immutable records.
- GOAL: Leverage JSON readability, ensure integrity via formal validation, and optimize agent throughput with atomic updates.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 JSON Governance
- Ubiquitous: The system shall use standard `serde_json` for all serialization/deserialization.
- Ubiquitous: The system shall treat `.json` files as the exclusive Primary Source of Truth for state.

### 2.2 Schema Enforcement
- Event-driven: Before any `write_*` or `patch_*` operation, the system shall validate the (resulting) object against the canonical JSON Schema definition.
- Ubiquitous: Canonical JSON Schema definitions for all stateful entities (Manifest, Task, Pulse, Crisis) shall be maintained in `forge/assets/schemas/`.

### 2.3 Partial State Updates (Patching)
- Ubiquitous: The system shall support atomic partial updates (Patches) to all stateful JSON files.
- Event-driven: When a patch operation is requested, the system shall apply it atomically.
- Ubiquitous: All facility commands (e.g., `forge sync`, `forge work`) SHALL utilize granular patching for status updates and incremental changes, avoiding full-file rewrites.
- Ubiquitous: Agents shall be provided with MCP tools (e.g., `patch_task`, `patch_manifest`, `patch_pulse`, `patch_crisis`) that perform granular state modifications.

### 2.4 Cleanup
- Ubiquitous: The system shall purge all dual-format/migration logic (TOON) from the core codebase.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Provable Properties
- P-1 (Strict Schema): All Registry and Runtime files MUST validate against their respective canonical JSON Schemas.
- P-2 (Atomicity): All partial updates must be atomic. If validation fails, the target state remains original and consistent.
- P-3 (Efficiency): State propagation shall prioritize `patch` operations over full-artifact rewrites.

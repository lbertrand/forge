# S0001: INFRASTRUCTURE FOUNDATION

## 1. STATEMENT OF INTENT
- INTENT: Define foundational infrastructure for the Forge software manufacturing facility.
- COMPONENTS: Core CLI orchestration, MCP-based toolserver (The Furnace), and atomic registry management system.
- IMPLEMENTATION: Rust-based facility utilizing tokio for async operations and git CLI for worktree management.

## 2. FUNCTIONAL REQUIREMENTS (EARS)

### 2.1 CLI Orchestration (The Smart Launcher)
- Ubiquitous: The system shall provide the forge CLI as a unified entry point for all facility operations as a single binary.
- Ubiquitous: The system shall automatically verify if the MCP Server (The Furnace) is available before executing any command that requires tools.
- Ubiquitous: The system shall provide a subcommand (forge furnace) that the Smart Launcher invokes to start the facility's toolset via stdio or SSE.
- Ubiquitous: The system shall ensure the forge binary embeds the core Forge Specs as internal assets.
- Event-driven: When the Director issues the init command, the system shall bootstrap the directory structure and initialize the project manifest.
- Event-driven: When the Director issues the update command, the system shall synchronize specs and protocols by overwriting with updated templates while preserving project markers.
- Event-driven: When the Director issues orchestration commands (vision, plan, work, review, merge), the system shall trigger the corresponding phase transitions.
- Event-driven: When the Director issues the review command, the system shall execute mandated quality gates (RE-25, RE-26).
- Event-driven: When the Director issues the status command, the system shall report the real-time state of the Registry.

### 2.2 The Furnace (MCP Toolserver)
- Ubiquitous: The system shall ensure The Furnace exposes a Model Context Protocol (MCP) interface for agents.
- Ubiquitous: The system shall ensure The Furnace maintains an audit.log in the forge/ directory that records every MCP tool call (Ref: B0003-T13).
- Ubiquitous: The system shall ensure all Registry manipulation logic resides exclusively in the forge-core crate to ensure a single source of truth (RE-11).
- Ubiquitous: The system shall implement a Protocol Validator within the forge-core crate that analyzes git history and test logs to enforce TDD compliance (RE-1 to RE-4).
- Ubiquitous: The system shall provide a registryops toolset for atomic, thread-safe updates to the JSON registry.
- Ubiquitous: The system shall provide a workspaceops toolset for managing Git Worktrees (RE-7).

### 2.3 Atomic Registry Management
- Ubiquitous: The system shall maintain a hierarchical registry (Manifest -> Blueprints -> Tasks).
- Ubiquitous: The Registry JSON files shall be treated as the absolute Primary Source of Truth (RE-11).
- Ubiquitous: The implementation status of higher-level entities shall be computed dynamically from constituent tasks (RE-19).
- Ubiquitous: All registry updates shall be performed via an Atomic Transaction wrapper that handles process-level and thread-level locking.

### 2.4 EARS-Compliant Requirement Tracking
- Ubiquitous: The system shall parse and validate EARS syntax within Specification files (RE-13).
- Ubiquitous: The system shall map every atomic task (Txxx) to at least one EARS requirement in the parent Specification.

## 3. VERIFICATION-FIRST DESIGN

### 3.1 Edge Case Catalog
- Race Conditions: GIVEN multiple agents attempting to update the Registry simultaneously, WHEN race conditions occur on manifest.json, THEN the system SHALL ensure atomicity.
- Isolation Breach: GIVEN a sub-agent attempting to access files, WHEN the files are outside its forge/workspaces/<task_id> directory, THEN the system SHALL block the isolation breach.
- Spec Mismatch: GIVEN a sub-agent being spawned, WHEN it has an incompatible or outdated Spec version, THEN the system SHALL detect the spec mismatch.
- Orphaned Worktrees: GIVEN a task is completed or aborted, WHEN Git Worktrees are not pruned, THEN the system SHALL prevent orphaned worktrees from leading to storage exhaustion.
- Context Overload: GIVEN a task with too many EARS requirements, WHEN it leads to context window exhaustion, THEN the system SHALL handle the context overload.

### 3.2 Provable Properties (Invariants)
- P-1 (Status Monotonicity): A task's status shall only transition forward (e.g., PENDING -> READY -> IN_PROGRESS -> REVIEW -> COMPLETED), except when explicitly reset for REWORK.
- P-2 (Registry Atomicity): Any Registry update operation shall either succeed entirely or fail without modifying any file.
- P-3 (Worktree Hermeticity): No file modification outside the assigned workspace path shall be permitted during a task pulse.
- P-4 (Coverage Integrity): The aggregate line coverage of the src/ directory shall never decrease after an APPROVED merge.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Agent persona definitions and delegation behavior (Foreman, Smith, Inspector, Auditor, Chief) — Reserved for S0002 (Operational Excellence).
- Non-Goal: Merge/integration execution and Crisis (STUCK/DEAD-LETTER) escalation workflows — Reserved for S0003 (Integration & Crisis Management).
- Non-Goal: RFC 6902 partial patching and full JSON Schema governance — S0001 only mandates read-time schema validation (T04a); granular `patch_*` tools and canonical schema distribution are Reserved for S0014.
- Non-Goal: Distributed or multi-machine facility orchestration (The Furnace and Registry are local-filesystem/single-host only).

### 4.2 Technical Constraints (RE-35)
- `tokio`: async runtime for CLI and Furnace; required for concurrent worker/heartbeat management.
- `axum`: HTTP/SSE transport for the Furnace MCP server (B0001-T13).
- `clap`: CLI argument parsing for the forge binary.
- `serde` / `serde_json`: canonical Registry JSON serialization.
- `fs2`: process-level (file) locking for `AtomicTransaction` (B0001-T04c).
- `git2`: Git worktree management for workspace isolation (B0001-T05, T15).
- `jsonschema`: Registry schema validation on read (B0001-T04a).
- `rust-embed`: embeds core Forge Specs, protocol.md, and `.gitignore` as internal binary assets (B0001-T20, T26).
- `walkdir`: dynamic task discovery by scanning `tasks/` directories (B0001-T11).

### 4.3 Architectural Rationale
- Selected Approach: Rust multi-crate workspace (`forge-core`, `forge-cli`, `furnace-mcp`) with a background MCP server (The Furnace) exposing tools over stdio/SSE; a two-level `AtomicTransaction` (file lock + in-memory `RwLock`) guards all Registry writes; Git worktrees provide per-task filesystem isolation.
- Alternatives Considered: A single monolithic crate was discarded — it would break the single-source-of-truth mandate (RE-11) and prevent `forge-core` reuse across both the CLI and the Furnace binary. A database-backed Registry (e.g. SQLite) was discarded in favor of plain JSON — JSON diffs remain human-reviewable in git, whereas a database would break git-native traceability. A separate long-lived microservice/daemon architecture was discarded in favor of an on-demand background process launched by the Smart Launcher — lower operational overhead for a single-facility deployment.
- Expected Consequences: The JSON+file-lock Registry is a single-writer bottleneck by design (P-2 Registry Atomicity) — acceptable at single-facility scale but not horizontally scalable. Git worktree isolation ties the facility to local filesystem semantics; no support for remote/distributed workspaces. Compile-time embedding via `rust-embed` means spec/protocol updates only reach existing projects through an explicit `forge update` pass (B0001-T27), not automatically.

### 4.4 Identifier Format Deviations (RE-49/RE-50)
- Grandfathered: Tasks `T04a`, `T04b`, `T04c` predate strict RE-49/RE-50 enforcement and use non-conforming suffixed IDs. Retroactive renumbering is intentionally out of scope: 17 git commits already reference these suffixed IDs directly (e.g. `B0001-T04a`, `B0001-T04b`, `B0001-T04c`), and renumbering would require shifting every subsequent task ID (`T05`-`T31`) and their `depends_on`/`blocks` cross-references without fixing any actual traceability problem. New tasks MUST use strict 2-digit `Tzz` IDs.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- Initialization Success: forge init creates a functional Forge environment.
- Atomic Integrity: Registry updates are proven to be atomic via stress tests.
- Infrastructure Coverage: 100% line coverage for the infrastructure core (RE-5).

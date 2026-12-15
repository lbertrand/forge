# Changelog

All notable changes to the Forge Software Manufacturing Facility are documented in this file.

## [1.0.0] - 2026-12-14

First GA release of **Forge**, a terminal-native, hierarchical multi-agent software manufacturing facility built atop the **Antigravity CLI (`agy`)** and **The Furnace** MCP server, enforcing Specification-Driven Development (SDD) and Test-Driven Development (TDD).

### Platform & Architecture
- **Rust 2024 Workspace (MSRV `1.89`)**: Modular 3-crate architecture (`forge-core`, `furnace-mcp`, `forge-cli`) with a strict zero-I/O **Pure Core** (`crates/forge-core/src/pure/`).
- **Embedded Facility Assets**: Agent personas, protocol mandates, Markdown templates, and JSON schemas compiled directly into the `forge` binary via `rust-embed` and synchronized via `forge init` / `forge update`.
- **macOS Seatbelt Containment (`sandbox-exec`)**: Role-based filesystem write isolation restricting unprivileged agents to their assigned `forge/_runtime/workspaces/<global_id>` and `forge/_runtime/tasks/<global_id>` directories while protecting `forge/registry/` and sensitive host directories (`.ssh`, `.aws`, `.gnupg`).
- **Antigravity CLI (`agy`) Orchestration**: Binary discovery (`<project_root>/bin/agy` or `PATH`), quota telemetry caching, and persona-to-model matrix resolution with automatic failover.

### The 9-Agent Swarm & SDD/TDD Workflow
- **Hierarchical Roles**: **Governor** (orchestrator), **Analyst** (`vision.md` + Specifications), **Planner** (Blueprints + Tasks), **Foreman** (context packing & crisis triage), **Smith** (Red-Green-Refactor TDD), **Inspector** (behavioral & ATAM verification), **Auditor** (architectural purity, coverage, CRAP, mutation), **Chief** (HITL release envelope), and **Integrator** (autonomous merging).
- **Atomic Registry & Truth Chain**: Transactional `manifest.json` + Markdown Specifications/Blueprints/Tasks + per-task `pulse.json` and `findings.log` with schema migration and active state reconciliation.
- **Isolated Git Worktrees & Industrial Merge**: Every task executes in its own Git worktree and branch (`task/<global_id>`), followed by `--no-ff` merging, semantic `manifest.json` conflict resolution, worktree/branch pruning, and archival sweeps.

### The Furnace MCP Server (`furnace`)
- **Dual Transport**: Supports both HTTP/SSE daemon mode (`forge furnace start|stop` with lock-file lifecycle guards) and `--stdio` mode.
- **RBAC-Enforced Toolset**: Transactional registry tools (`read_manifest`, `read_gates`, `read_specification`, `read_blueprint`, `read_task_definition`, `transition_task`), workspace tools (`add_worktree`, `remove_worktree`, `prune_worktree`, `sanitize`), pulse/audit tools (`read_pulse`, `patch_pulse`, `transition_pulse_phase`, `read_crisis`, `patch_crisis`, `read_findings`, `append_finding`, `read_audit_log`, `append_audit`), and verification gates.

### CLI & Telemetry
- **Core Commands**: `forge init`, `forge vision`, `forge plan`, `forge work`, `forge status`, `forge explore`, `forge priority`, `forge update`, and `forge furnace start|stop`.
- **Interactive Quota & Matrix Telemetry**: `forge status` renders cached quota tiers and spawns background refreshes on interactive terminals without blocking piped output.
- **3-Level Specification Explorer**: `forge explore [Sxxxx] [--all]` provides interactive drill-down across Specifications, Blueprints, Tasks, and rendered Markdown artifacts.
- **Terminal Markdown Formatting**: Clean ANSI formatting for agent logs, findings, tables, and GitHub-style alerts.

### Runtime Hygiene & Archive Retention
- **Strict `_runtime` Boundary**: All transient workspaces, active pulses, audit logs, quota caches, and completed task archives (`forge/_runtime/archives/`) live under the gitignored `forge/_runtime/` directory.
- **Automated Retention Pruning**: `AuditLog::prune_archives` runs automatically on `forge work` startup and `industrial_merge` finalization with a **30-day** default (`config.retention.archive_retention_days`, set `0` to disable).

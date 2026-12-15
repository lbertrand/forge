![The Facility](assets/header.png)

# FORGE: THE INDUSTRIAL SOFTWARE FACILITY

[![CI](https://github.com/lbertrand/forge/actions/workflows/ci.yml/badge.svg)](https://github.com/lbertrand/forge/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/lbertrand/forge?label=release)](https://github.com/lbertrand/forge/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust MSRV](https://img.shields.io/badge/rust-1.89%2B-orange.svg)](Cargo.toml)
[![Platform](https://img.shields.io/badge/platform-macOS%20Apple%20Silicon-lightgrey.svg)](https://github.com/lbertrand/forge/releases)
[![Site](https://img.shields.io/badge/docs-GitHub%20Pages-06b6d4.svg)](https://lbertrand.github.io/forge/)

```text
    __________  ____  ____________
   / ____/ __ \/ __ \/ ____/ ____/
  / /_  / / / / /_/ / / __/ __/   
 / __/ / /_/ / _, _/ /_/ / /___   
/_/    \____/_/ |_|\____/_____/   
```

**Forge** is a terminal-native, hierarchical multi-agent software manufacturing facility. Built atop the **Antigravity CLI (`agy`)**, it transforms Large Language Models into a disciplined engineering swarm by enforcing absolute adherence to **Specification-Driven Development (SDD)** and **Test-Driven Development (TDD)**.

---

## 🧠 Core Engineering Philosophy

Every interaction within the Forge is governed by five foundational mandates:
*   **Agnosticism:** Verify local context; never assume patterns or libraries.
*   **Intent-Driven:** Implementation is a derivative of intent, never the reverse.
*   **Adversarial Skepticism:** Assume the first "Green" state is a false positive.
*   **Chesterton's Fence:** Understand the "Why" before changing the "What."
*   **Anti-Shortcut:** Rebut your own rationalizations; "trivial" means "untested."

---

## 🏭 The Swarm

The Forge is staffed by specialized AI agents operating as a "Skeptical Staff Engineering" team.

| Role | Title | Responsibility |
| :--- | :--- | :--- |
| **The Governor** | *The Brain* | Persistent orchestration loop that manages production lines and `[i/a/q]` crisis escalations. |
| **The Analyst** | *The Visionary* | Maintains **vision.md** and **Specifications (Sxxxx)** via the multi-pass **Facilitation Protocol**. |
| **The Planner** | *The Architect* | Decomposes Specs into **Blueprints (Byyy)** and **Tasks (Tzz)** via **Architectural Dialogue**. |
| **The Smith** | *The Builder* | Executes the **TDD Pulse** (Red-Green-Refactor) with Socratic Rubber Ducking in isolation. |
| **The Inspector** | *The Adversary*| Disproves behavioral logic and tests **Quality Attribute Scenarios (ATAM)**. |
| **The Auditor** | *The Critic* | Enforces **Architectural Purity**, 100% coverage, and conducts **Autonomous Pre-Mortems**. |
| **The Foreman** | *The Orchestrator*| Manages context packing, worktrees, and **Interactive Crisis Triage** (`RE-45`). |
| **The Chief** | *The Gatekeeper*| Compiles **Socratic Pre-Mortem Release Envelopes** for Human-in-the-Loop approval. |
| **The Integrator** | *The Facilitator*| Autonomously integrates APPROVED tasks and prunes workspaces. |

---

## 🔥 The Furnace (Infrastructure)

At the core of the facility lies **The Furnace** (our MCP Server). It powers the swarm with industrial capabilities:
*   **Atomic Registry:** A corruption-proof JSON ledger of all Blueprints and Tasks.
*   **Git Worktrees:** Clean-room isolation for every task to prevent filesystem leaks.
*   **Live Unified Stream:** Industrial logging format `[TIMESTAMP] [AGENT] [TASK]` for full observability.

---

## 🚀 Ignition

### Prerequisites
*   **macOS** (Apple Silicon; uses macOS Seatbelt `sandbox-exec` for agent containment).
*   **Antigravity CLI (`agy`)** installed and accessible in your `PATH`.
*   **Rust 1.89+** (only required when building or installing from source).

### Installation (v1.0.0 Release)

#### Option 1: Pre-built macOS Release Binaries (GitHub Releases)
```bash
curl -fsSLO https://github.com/lbertrand/forge/releases/download/v1.0.0/forge-v1.0.0-aarch64-apple-darwin.tar.gz
curl -fsSLO https://github.com/lbertrand/forge/releases/download/v1.0.0/forge-v1.0.0-aarch64-apple-darwin.tar.gz.sha256
shasum -a 256 -c forge-v1.0.0-aarch64-apple-darwin.tar.gz.sha256
tar -xzf forge-v1.0.0-aarch64-apple-darwin.tar.gz -C ~/.cargo/bin forge furnace
```

#### Option 2: Install from Git via Cargo
```bash
cargo install --git https://github.com/lbertrand/forge.git --tag v1.0.0 --locked forge-cli furnace-mcp
```

#### Option 3: Build & Install from a Local Clone
```bash
# Build production release binaries
cargo build --release --locked

# Install forge and furnace binaries to PATH (~/.cargo/bin)
cargo install --path crates/forge-cli --locked --force
cargo install --path crates/furnace-mcp --locked --force

# Verify installed release version
forge --version
# Output: forge 1.0.0
```

### CLI Discovery & Environment
*   **Antigravity Binary (`agy`)**: Forge checks `<project_root>/bin/agy` first, then falls back to `agy` in your system `PATH`.
*   **`FORGE_ADDR`**: Optional `host:port` override for The Furnace HTTP server (`forge furnace start --addr` also overrides it).

### Bootstrap a New Project
```bash
# 1. Initialize the Facility
forge init

# 2. Define Vision & Specifications (vision.md, Sxxxx)
# (Spawns Analyst to elicit requirements and constraints)
forge vision

# 3. Architect Blueprints & Tasks (Byyy, Tzz)
# (Spawns Planner to decompose Specs into Blueprints and Tasks)
forge plan

# 4. Engage the Governor
forge work

# 5. Monitor the Facility (Registry state, active workers)
forge status
```

### CLI Reference

| Command | Description |
| :--- | :--- |
| `forge init` | Initialize `forge/registry/`, `forge/assets/`, `.agents/`, and `.gitignore`. |
| `forge vision` | Spawn the **Analyst** to author `vision.md` and Specifications. |
| `forge plan [Sxxxx]` | Spawn the **Planner** to decompose a Specification into Blueprints and Tasks. |
| `forge work` | Engage the **Governor** to execute ready tasks and merge approved ones. |
| `forge status` | Report project progress, active workers, and model quota telemetry. |
| `forge explore [Sxxxx] [--all \| -a]` | Interactive 3-level drill-down (spec catalog → blueprint/task tree → rendered Markdown viewer; `--all` includes verified/deprecated specs). |
| `forge priority` | Interactively reorder the Specification production schedule. |
| `forge update` | Synchronize an existing project with the latest Facility assets. |
| `forge furnace start [--addr ADDR] \| stop` | Manually manage The Furnace MCP server (auto-managed by `work`/`vision`/`plan`). |

### Runtime State & Archive Retention
Transient workspaces, active pulses, audit logs, and task archives live under the gitignored `forge/_runtime/` directory (`forge/_runtime/archives/`). Expired archives are pruned automatically on `forge work` startup and `industrial_merge` finalization using `config.retention.archive_retention_days` (default `30` days; set `0` to disable).

---

## 📜 The Protocol

Every agent in this facility operates under the **[Forge Production Protocol](./forge/assets/protocol.md)**.
*   **Red-Green-Refactor (`RE-01`, `RE-03`, `RE-04`)** & **Prove-It (`RE-02`)**: Failing tests or reproduction proofs are mandatory before implementation.
*   **Coverage (`RE-05`)**: 100% line coverage for Pure Core (`crates/*/src/pure/`) and >= 90% for Effectful Shell.
*   **HITL Integration Gate (`RE-37`)**: No code is merged into `main` without explicit Director approval via the Chief persona.
*   **Mandatory HITL (`RE-54`)**: Every agent spawn requires explicit Director approval in interactive mode.

---

## 🗺️ The Workflow

```mermaid
graph TD
    %% Strategic Layer
    Director((Director/User)) -->|vision/plan| Analyst[Analyst/Planner]
    Analyst -->|Sxxxx/Bxxxx| Registry[(The Registry)]

    %% Orchestration Layer
    Registry -->|READY Task| Governor{Facility Governor}
    Governor -->|Continuous Pulse| Foreman[The Foreman]
    
    %% Implementation Layer
    subgraph "The Isolated Pulse (Worktree)"
        Foreman -->|Delegate| Smith[The Smith]
        Smith -->|TDD Pulse| Code[Implementation/Tests]
        Code -->|Verify| Inspector[Inspector] & Auditor[Auditor]
    end

    %% Quality Gate
    Inspector & Auditor -->|VERIFIED| Foreman
    Foreman -->|Status: REVIEW| Chief[The Chief]
    Director -->|Quality Gate| Chief
    
    %% Integration
    Chief -->|APPROVE| APPROVED[[Status: APPROVED]]
    APPROVED -->|Continuous Pulse| Integrator[The Integrator]
    Integrator -->|industrial_merge| Main((Main Branch))
    
    %% Feedback Loop
    Smith -.->|Failure/Friction| Planner[The Planner]
    Planner -.->|Re-Plan| Registry
```

### Autonomous Integration
Once a task is `APPROVED` via the Quality Gate, the **Facility Governor** may spawn the **Integrator** agent. The Integrator uses the `industrial_merge` MCP tool to autonomously perform the Git Merge, Archival Sweep, and Registry Sync, ensuring industrial parity and preserving a pristine main branch without manual intervention.

---

## 📄 Documentation & License

* **[Website](https://lbertrand.github.io/forge/)** — Overview, workflow, and quickstart.
* **[Changelog](CHANGELOG.md)** — Release history (`1.0.0`).
* **[Contributing](CONTRIBUTING.md)** — Architecture and quality guardrails.

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.


![The Facility](assets/header.png)

# FORGE: THE INDUSTRIAL SOFTWARE FACILITY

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
*   **Antigravity CLI (`agy`)** installed and accessible in your path.
*   **Rust** environment (for the framework core).

### Building & Installation (v1.0.0 Release)
Build and install the standalone Forge release binary into your system `PATH`:

```bash
# Build production release binaries
cargo build --release

# Install forge and furnace binaries to PATH (~/.cargo/bin)
cargo install --path crates/forge-cli
cargo install --path crates/furnace-mcp

# Verify installed release version
forge --version
# Output: forge 1.0.0
```

### CLI Discovery & Override Priority
The execution engine dynamically discovers the binary using the following priority logic:
1.  **`FORGE_AGY_BINARY`**: Environment variable specifying the exact path to the Antigravity binary (e.g. `/path/to/agy`).
2.  **`agy` in PATH**: The system searches for the `agy` binary in your system `PATH`.

#### Manual Override
To bypass dynamic discovery, you can explicitly force the Antigravity CLI using the `FORGE_FORCE_CLI` environment variable:
*   Set `FORGE_FORCE_CLI=agy` to force the Antigravity CLI.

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

### Additional Commands
* `forge priority`: Interactively reorder the Specification production schedule.
* `forge furnace start|stop`: Manually manage the MCP Server (The Furnace). Normally auto-managed by `forge work`/`forge vision`/`forge plan` — only needed for advanced/manual server control.
* `forge update`: Synchronize an existing project with the latest Facility assets.

---

## 📜 The Protocol

Every agent in this facility operates under the **[Forge Production Protocol](./forge/assets/protocol.md)**.
*   **Red-Green-Refactor** is mandatory (`RE-1` to `RE-3`).
*   **100% Line Coverage** is the minimum standard for Pure Core (`RE-4`).
*   **Continuous Re-Scan:** The facility supports simultaneous top-down and bottom-up evolution (`RE-37`).
*   **Mandatory HITL:** Every agent spawn requires explicit Director approval for safety (`RE-54`).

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

## 📄 License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.


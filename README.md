![The Facility](assets/header.png)

# FORGE: THE INDUSTRIAL SOFTWARE FACILITY

```text
    __________  ____  ____________
   / ____/ __ \/ __ \/ ____/ ____/
  / /_  / / / / /_/ / / __/ __/   
 / __/ / /_/ / _, _/ /_/ / /___   
/_/    \____/_/ |_|\____/_____/   
```

**Forge** is a terminal-native, hierarchical multi-agent software manufacturing facility. Built atop the **Goose AI Agent**, it transforms Large Language Models into a disciplined engineering swarm by enforcing absolute adherence to **Specification-Driven Development (SDD)** and **Test-Driven Development (TDD)**.

---

## 🏭 The Swarm

The Forge is not just a tool; it is a facility staffed by specialized AI agents operating under a master protocol.

| Role | Title | Responsibility |
| :--- | :--- | :--- |
| **The Governor** | *The Brain* | Persistent orchestration loop that manages the production line. |
| **The Analyst** | *The Visionary* | Distills abstract intent into concrete **EARS Specifications**. |
| **The Planner** | *The Architect* | Decomposes specifications into **Blueprints** and **Tasks**. |
| **The Smith** | *The Builder* | Executes the **TDD Pulse** (Red-Green-Refactor) in isolated workspaces. |
| **The Inspector** | *The QA* | Validates logic and requirements against the Specification. |
| **The Auditor** | *The Critic* | Enforces the 100% coverage mandate and Protocol compliance. |
| **The Foreman** | *The Orchestrator*| Manages task lifecycles, worktrees, and delegation. |
| **The Chief** | *The Final Arbiter*| The final human-in-the-loop quality gate for task **Approval**. |

---

## 🔥 The Furnace (Infrastructure)

At the core of the facility lies **The Furnace** (our MCP Server). It powers the swarm with industrial capabilities:
*   **Atomic Registry:** A corruption-proof JSON ledger of all Blueprints and Tasks.
*   **Git Worktrees:** Clean-room isolation for every task to prevent filesystem leaks.
*   **Live Unified Stream:** Industrial logging format `[TIMESTAMP] [AGENT] [TASK]` for full observability.

---

## 🚀 Ignition

### Prerequisites
*   **Goose AI Agent** installed and accessible in your path.
*   **Rust** environment (for the framework core).

### Bootstrap a New Project
```bash
# 1. Initialize the Facility
forge init

# 2. Define the Vision (S0000)
forge vision

# 3. Architect the System (Bxxxx)
forge plan

# 4. Engage the Governor (Continuous Production)
forge work --continuous
```

---

## 📜 The Protocol

Every agent in this facility operates under the **[Forge Production Protocol](forge/protocol.md)**.
*   **Red-Green-Refactor** is mandatory (`RE-1` to `RE-3`).
*   **100% Line Coverage** is the minimum standard (`RE-4`).
*   **Bi-Directional Evolution:** Top-down vision meets bottom-up reality (`RE-22`).
*   **Non-Blocking Autonomy:** Zero interactive prompts during production pulses (`RE-23`).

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
    Director -->|forge merge| Main((Main Branch))
    
    %% Feedback Loop
    Smith -.->|Failure/Friction| Planner[The Planner]
    Planner -.->|Re-Plan| Registry
```

---

## 🛠️ Maturity Roadmap (S0004)
1. **The Furnace:** Minimum viable infrastructure (CLI/MCP). **(COMPLETE)**
2. **The First Pour:** Autonomous build-out of core recipes. **(COMPLETE)**
3. **Level 4 Autonomy:** Cognitive orchestration and native Anvil execution. **(ACTIVE)**

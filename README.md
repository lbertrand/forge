![The Facility](header.png)

# FORGE: THE DISCIPLINED AI AGENCY

```text
    __________  ____  ____________
   / ____/ __ \/ __ \/ ____/ ____/
  / /_  / / / / /_/ / / __/ __/   
 / __/ / /_/ / _, _/ /_/ / /___   
/_/    \____/_/ |_|\____/_____/   
```

**Forge** is a terminal-native, hierarchical multi-agent framework built atop the **Goose AI Agent**. It transforms Large Language Models into a decentralized software agency by enforcing absolute adherence to the **Protocol** of code quality through Specification-Driven Development (SDD) and Test-Driven Development (TDD).

---

## 🏭 The Facility

The Forge is not just a tool; it is a facility staffed by specialized AI agents.

| Role | Title | Responsibility |
| :--- | :--- | :--- |
| **The Analyst** | *The Visionary* | Distills abstract ideas into a concrete **Product Vision**. |
| **The Planner** | *The Architect* | Decomposes the vision into technical **Blueprints** and **Tasks**. |
| **The Smith** | *The Builder* | Executes the **TDD Pulse** (Red-Green-Refactor) in isolated workspaces. |
| **The Inspector** | *The QA* | Validates functionality and edge cases. |
| **The Auditor** | *The Critic* | Enforces security standards and the Protocol. |
| **The Foreman** | *The Orchestrator*| Manages the **Furnace**, worktrees, and agent delegation. |
| **The Chief** | *The Lead Engineer*| The final human-in-the-loop quality gate. |

---

## 🔥 The Furnace (Infrastructure)

At the core of the facility lies **The Furnace** (our MCP Server). It powers the agents with critical skills:
*   **Atomic Registry:** A corruption-proof ledger of all Blueprints and Tasks.
*   **Git Worktrees:** Physical isolation for every task to prevent filesystem drift.
*   **Phase Management:** Fluid state transitions for the agency.

---

## 🚀 Ignition

### Prerequisites
*   **Goose AI Agent** installed and accessible in your path.
*   **Git** initialized in your project.

### Bootstrap a New Project
```bash
# 1. Initialize the Facility
forge init

# 2. Define the Vision (Interactive)
forge vision --ui

# 3. Architect the System
forge plan --ui

# 4. Light the Furnace (Start Construction)
forge work
```

---

## 📜 The Protocol

Every agent in this facility operates under the **[Forge Production Protocol](protocol.md)**.
*   **Red-Green-Refactor** is mandatory.
*   **100% Coverage** is the standard.
*   **No Merges** without The Chief's approval.

---

## 🗺️ The Workflow

```mermaid
graph TD
    %% Strategic Layer
    Director((Director/User)) -->|Inspiration| Analyst[The Analyst]
    Analyst -->|Product Vision| Vault[(The Vault)]
    Vault -->|S-Level Specification| Planner[The Planner]
    Planner -->|Technical Blueprint| Registry[(The Registry)]

    %% Operational Layer
    Registry -->|Task TXXX| Foreman[The Foreman]
    Foreman -->|Initialize| Workspace[[Workspace/Worktree]]
    
    subgraph "The TDD Pulse"
        Foreman -->|Delegate: RED| Smith[The Smith]
        Smith -->|Write Failing Test| Workspace
        Workspace -->|Test Failed| Foreman
        
        Foreman -->|Delegate: GREEN| Smith
        Smith -->|Minimal Code| Workspace
        Workspace -->|Test Passed| Foreman
        
        Foreman -->|Delegate: REFACTOR| Inspector[The Inspector] & Auditor[The Auditor]
        Inspector -->|Validate Logic| Workspace
        Auditor -->|Check Standards| Workspace
    end

    %% Finalization
    Inspector & Auditor -->|Approval| Foreman
    Foreman -->|Status: REVIEW| Chief[The Chief]
    Director -->|Interact| Chief
    
    Chief -->|REJECT: Implementation| Foreman
    Chief -->|REJECT: Design| Planner
    Chief -->|APPROVE| READY[[Status: READY FOR MERGE]]
    
    READY -->|forge merge| Main((Main Branch))
    Main -->|Prune| Workspace
    Main -->|Final Sync| Registry
```

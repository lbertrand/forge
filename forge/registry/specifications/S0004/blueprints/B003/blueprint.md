# S0004-B003: Anvil Integration & Launchers

## 1. OBJECTIVE
Fully integrate the selected Anvil engine into the Forge and migrate all CLI subcommands to native agent launchers, achieving zero-dependency autonomous manufacturing.

## 2. TECHNICAL DESIGN

### 2.1 Engine Integration & Hardening
Integrate the library into `forge-core` and implement the Forge Protocol wrapper, including unified audit logging and cognitive stagnation detection.

### 2.2 Launcher Migration
Refactor `vision`, `plan`, `work`, and `review` into thin launchers that delegate to internal native agents.

## 3. Implementation Plan (Tasks)

- **T08: Engine Integration**: Integrate the selected engine and Forge Protocol wrapper. (PENDING)
- **T09: Audit & Stagnation**: Implement unified audit logging and stagnation detection. (PENDING)
- **T10: Migrate CLI Launchers**: Refactor all primary subcommands to use native agent reasoning. (PENDING)

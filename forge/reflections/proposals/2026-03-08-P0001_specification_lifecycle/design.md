# DESIGN: P0001 (Advanced Specification Lifecycle)

## 1. TECHNICAL APPROACH

### 1.1 Specification Merging Mechanism
The **Planner** agent will be responsible for merging `spec_delta.md` files into the main `Sxxxx` specifications. This will be implemented as a specialized tool within the `forge-core` crate:
- **Parser:** Reads the `spec_delta.md` and identifies the target file and section.
- **Integrator:** Performs a surgical update of the target Markdown file, ensuring that EARS and BDD sections are correctly placed.
- **Registry Update:** Automatically updates the `status` of the Proposal to `INTEGRATED` in the registry.

### 1.2 BDD Validation logic
The **Inspector** and **Auditor** agents will be updated to parse BDD scenarios (`GIVEN / WHEN / THEN`) from the Specification/Blueprint and verify that the implementation's test suite includes corresponding test cases.
- **Protocol Gate:** A new static analysis gate (`RE-31`) will be added to the `manifest.json` to verify the presence of BDD scenarios in all new Blueprints.

### 1.3 Proposal Lifecycle Automation
The `forge` CLI will be extended with a new subcommand suite:
- `forge proposal create <name>`: Bootstraps a new proposal directory with template files.
- `forge proposal status`: Reports on the status of all active proposals.
- `forge proposal apply <id>`: (Internal tool for the Planner) Merges the delta, updates the spec, and archives the proposal.

## 2. AGENT INTERACTION DESIGN

### 2.1 The Proposal Hand-off
1.  **Analyst** -> `forge proposal create`.
2.  **Analyst** -> Writes `proposal.md`, `spec_delta.md`, `design.md`.
3.  **Analyst** -> `forge status` shows the proposal is `PROPOSED`.
4.  **Director** -> Reviews and sets status to `APPROVED`.
5.  **Planner** -> Spawns, detects `APPROVED` proposal.
6.  **Planner** -> `forge proposal apply`.
7.  **Planner** -> Continues with Blueprint/Task decomposition.

## 3. ARCHIVAL STRATEGY
All integrated proposals will be moved to `forge/reflections/proposals/YYYY-MM-DD-Pxxxx_<name>/`. This keeps the `proposals/` directory clean while maintaining a permanent record of the "Why" and "How" behind every architectural change.

## 4. IMPACT ON EXISTING CORE
- `forge-core/src/registry.rs`: Add `Proposal` data structure and status enum.
- `forge-core/src/validator.rs`: Add BDD scenario parsing and verification logic.
- `forge-cli/src/commands/`: Add `proposal.rs` for the new subcommands.

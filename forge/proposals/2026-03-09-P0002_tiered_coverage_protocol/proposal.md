# Proposal P0002: Tiered Coverage Protocol

## 1. Problem Statement
The current dogmatic 100% line coverage requirement (**RE-4**) creates significant operational friction. Agents often become stuck in "Coverage Gymnastics," attempting to mock obscure OS-level errors (e.g., disk full, permission denied during a single metadata write) that provide low architectural value. This leads to fragile tests and pulse timeouts.

## 2. Proposed Change
Evolve **RE-4** from a flat mandate to a tiered model that distinguishes between critical business logic (**Pure Core**) and peripheral interaction logic (**Effectful Shell**).

### Protocol Delta (RE-4):
- **Pure Core:** 100% line coverage remains mandatory.
- **Effectful Shell:** Minimum 95% aggregate line coverage.
- **Justification:** Any remaining gaps in the Shell MUST be documented in the source code as "Pragmatic Exclusions" (e.g., using `#[cfg(not(tarpaulin))]` or similar attributes).

## 3. Impact Analysis
- **Stability:** High. Critical logic remains perfectly verified.
- **Velocity:** Improved. Agents can conclude tasks faster without struggling over unreachable error branches.
- **Rigor:** Maintained. The 5% buffer is only for the Shell, and the Auditor will still verify that the Core is at 100%.

## 4. Verification Plan
- Update `ProtocolValidator` in `forge-core` to support tiered thresholds.
- Update `Auditor` agent spec to accept the 95% aggregate threshold.

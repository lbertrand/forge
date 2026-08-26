# B005: Anvil Staged Rollout

## 1. OBJECTIVE
- INTENT: Satisfy S0004 Section 3.5 (Scope & Staged Rollout), Section 4 (Language Proof PoC), and Section 6 (Success Criteria) by adopting the fully-wrapped native engine role-by-role, starting with the lowest-risk role, with a reversible fallback at every step.
- GOAL: Smith, Inspector, and Auditor each run successfully on the native engine, adopted incrementally and independently reversible, with the Language Proof re-validated through the complete wrapped stack.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
Rollout is gated by a feature flag (e.g. `FORGE_ANVIL_ROLES`, a comma-separated role allowlist, mirroring the existing `FORGE_FORCE_CLI` override pattern) read at spawn time: if a role is listed, the spawner routes to `AnvilEngine` (B002-B004); otherwise it uses the existing `agy`/`gemini` executor unchanged. Each task in this blueprint adds exactly one role to the allowlist path, in ascending order of risk, so a regression is isolated to the most recently added role and trivially reverted by removing it from the flag.

> Sequencing note: per RE-9 (Local-Only Dependencies), Registry `depends_on` is scoped to tasks within the same blueprint — T01 carries no formal Registry dependency on B004. Do not begin this blueprint before B004 is complete: T01 requires the full protocol-enforcement stack (role/scope gating, stagnation detection, audit logging, credential hardening) to already be in place before routing a real role to the native engine.

### 2.2 Interface Contracts (RE-29)
- Spawner integration: existing `SpawnConfig`/executor-selection logic (crates/forge-cli/src/commands/work/worker/executor/) gains a branch checking `FORGE_ANVIL_ROLES` before falling through to the existing `agy`/`gemini` selection.

### 2.3 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- No new boundaries — reuses `AnvilEngine` (B003) and `ProtocolWrapper` (B004) as already-abstracted units; this blueprint is integration/rollout, not new core logic.

### 2.4 Integration, Mounting & Routing Architecture (RE-81, RE-82)
- Feature Flag Gating: Mount point: Worker Executor (`crates/forge-cli/src/commands/work/worker/executor/mod.rs`) | Route/Command: `FORGE_ANVIL_ROLES` parsing | Event/Trigger: Persona spawn decision
- Native Anvil Dispatch: Mount point: Anvil Engine (`crates/forge-core/src/anvil/engine.rs`) | Route/Command: Task pulse execution | Event/Trigger: Turn loop execution for permitted roles

### 2.5 Hyrum's Law Awareness
- Existing findings/audit-log consumers (Chief, Foreman) may have implicit assumptions about log formatting or timing baked in from years of exclusively `agy`/`gemini`-driven pulses; the first native-engine rollout (T01, Inspector) is the first real test of whether those assumptions hold.

### 2.6 External Dependencies (RE-35)
- None new.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- Flag Absent: GIVEN `FORGE_ANVIL_ROLES` is unset, WHEN any role is spawned, THEN it SHALL use the existing `agy`/`gemini` executor exactly as today — zero behavior change for projects that don't opt in.
- Partial Rollout: GIVEN `FORGE_ANVIL_ROLES=inspector`, WHEN a Smith pulse is spawned, THEN it SHALL still use the existing executor, confirming per-role isolation.
- Rollback: GIVEN a role has been added to the native engine and a regression is found, WHEN the Director removes it from `FORGE_ANVIL_ROLES`, THEN that role SHALL immediately revert to the existing executor with no code change required.

### 3.2 Provable Properties (Invariants)
- P-1 (Default Neutrality): With `FORGE_ANVIL_ROLES` unset, facility behavior SHALL be bit-for-bit identical to pre-S0004 behavior.
- P-2 (Role Isolation): Enabling the native engine for one role SHALL have zero effect on any other role's execution path.

## 4. SUCCESS CRITERIA
- Inspector, Auditor, and Smith each complete a real task pulse end-to-end on the native engine.
- The Language Proof (Python/pytest) passes through the fully-wrapped engine, not a bare library call.
- Each role's adoption is demonstrated to be independently reversible via the feature flag.

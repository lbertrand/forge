# B0005: AGENT AUTONOMY (THE ANVIL)

## 1. OBJECTIVE
- INTENT: Transition from external-agent dependencies to self-contained facility.
- SCOPE: Implement The Anvil native Rust-based cognitive engine and refactor subcommands.
- GOAL: Support requirements of Specification S0005.

## 2. TECHNICAL DESIGN (RE-32)

### 2.1 Architecture Overview
- THE ANVIL ENGINE: Native Rust-based cognitive execution loop in forge-core.
- REASONING LOOP: Multi-turn reasoning and tool-calling loop compliant with MCP.
- PERSONA RUNNER: Abstraction layer for LLM providers (Gemini, OpenAI, Anthropic).
- AGENT LAUNCHERS: Orchestration subcommands refactored into cognitive agent launchers.
- REGISTRY DISPATCH: State transitions managed by agents reasoning about Registry Floor and the `production_schedule`.

### 2.2 Provable Properties (Invariants)
- P-1 (Spec Compliance): Anvil Engine shall strictly enforce tool restrictions and persona constraints.
- P-2 (Traceable Decisioning): Every decision made by Anvil Engine shall be recorded in audit.log.

### 2.3 External Dependencies
- rig / async-openai: LLM SDKs for provider integration.
- tokio: Async agent execution and timeout enforcement.
- serde: Agent history and Registry interaction serialization.

## 3. BDD SCENARIOS (RE-31)
- Turn Limit: GIVEN Anvil agent pulse, WHEN verdict not reached within max_turns, THEN system SHALL terminate and return error.
- Provider Outage: GIVEN request to LLM provider, WHEN provider does not respond, THEN system SHALL retry or fail with error.
- Spec Check: GIVEN sub-agent spawn request, WHEN spec name does not exist, THEN system SHALL abort and log error.

## 4. SUCCESS CRITERIA
- Native Execution: Anvil Engine successfully completes TDD pulse without external binaries.
- Agentized Launchers: All core facility subcommands refactored into agent-led launchers.
- Persona Enforcement: 100% adherence to constraints and restrictions verified.
- Provider Agnostic: Successful implementation of provider-agnostic interface in forge-core.

## 5. TASK LIST

| ID | Title | Status |
|----|-------|--------|
| B0005-T01 | Implement Centralized Subagent Spawning and Robust Spec Loading | COMPLETED |
| B0005-T02 | Agentize the Facility Governor | PENDING |
| B0005-T03 | Refactor forge vision to Agent Launcher | READY |
| B0005-T04 | Refactor forge plan to Agent Launcher | READY |
| B0005-T05 | Refactor forge review to Agent Launcher | PENDING |
| B0005-T06 | Refactor forge sync to Agent Launcher | PENDING |
| B0005-T07 | Refactor forge merge to Integrator Launcher | PENDING |
| B0005-T08 | Enable Subagent Feedback and Enforce Foreman Delegation Protocol | COMPLETED |
| B0005-T09 | Implement Asynchronous Subagent Management | DEPRECATED |
| B0005-T10 | Implement Agent-led HITL Approval Gate | READY |
| B0005-T11 | Implement Autonomous Conflict Resolution (RE-32) | READY |
| B0005-T12 | Implement facility_manage_priority Furnace Tool | PENDING |

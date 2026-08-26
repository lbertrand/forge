# B002: Anvil Foundation & Decision

## 1. OBJECTIVE
- INTENT: Satisfy S0004 Section 2 (Discovery & Selection) and Section 7 (ADR) by confirming the reasoning-library foundation and establishing the basic client + hermetic test harness for the Anvil.
- GOAL: A confirmed, spiked engine selection, a working `AnvilClient` implementation capable of a bare text round-trip against the chosen provider, and a fixture-recording mock for deterministic testing.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
This blueprint retires the single highest-risk unknown first: does the selected library actually work as documented, in this codebase, under the zero-dependency binary constraint? No tool-calling or protocol enforcement yet — that's B003/B004. Output is a minimal, working `AnvilClient` that can send a message and get a response back from a real provider, backed by a trait that a fixture-based mock can also implement.

### 2.2 Interface Contracts (RE-29)
- `AnvilClient` (trait): `async fn complete(&self, messages: &[Message]) -> Result<Message>` — no tool-calling in this blueprint, text-only.
- `RigAnvilClient` (struct): real implementation wrapping the selected library's provider client.
- `MockAnvilClient` (struct): fixture-recording/replaying implementation for hermetic tests.

### 2.3 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- LLM Provider Communication: Trait: `AnvilClient` | Real impl: `RigAnvilClient` | Test double: `MockAnvilClient`

### 2.4 Integration, Mounting & Routing Architecture (RE-81, RE-82)
- Anvil Client Mounting: Mount point: Anvil Engine Core (`crates/forge-core/src/anvil/client.rs`) | Route/Command: `complete()` invocation | Event/Trigger: Turn loop prompt dispatch
- Mock Fixture Harness: Mount point: Test Harness (`crates/forge-core/src/anvil/mock.rs`) | Route/Command: Hermetic test runner | Event/Trigger: Fixture playback in CI

### 2.5 Hyrum's Law Awareness
- Fixture files (recorded request/response pairs) are tied to the exact prompt/message shape at recording time; changing message construction upstream invalidates existing fixtures silently unless fixtures are versioned or content-hashed.

### 2.6 External Dependencies (RE-35)
- `rig-core` (pending B002-T01 confirmation): Rust library for LLM provider abstraction and tool-calling, MIT-licensed. Approval conditional on the spike in T01 confirming static-linking compatibility with S0018.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- Static Linking Regression: GIVEN the workspace is built with the selected library as a dependency, WHEN `otool -L`/equivalent is run on the resulting binary, THEN no new dynamic runtime dependencies SHALL appear beyond what S0018 already permits.
- Missing Credential: GIVEN no API key is present in the environment, WHEN `RigAnvilClient` attempts a call, THEN it SHALL return a clear configuration error, not a panic, and SHALL NOT log the (absent) key.
- Fixture Replay: GIVEN a recorded fixture for a given message, WHEN `MockAnvilClient::complete` is called with the same input, THEN it SHALL return the recorded response without any network access.

### 3.2 Provable Properties (Invariants)
- P-1 (No Local Tool Execution): `AnvilClient` implementations in this blueprint expose no tool-calling surface at all — confirms the intended sequencing (tool-calling is deliberately deferred to B003).
- P-2 (Credential Immunity): `RigAnvilClient`'s `Debug`/error implementations SHALL NOT include the raw API key in their output.

## 4. SUCCESS CRITERIA
- A confirmed ADR entry in S0004 Section 7, replacing the preliminary findings.
- `RigAnvilClient` successfully completes a real round-trip against the selected provider in a manual/ignored integration test.
- `MockAnvilClient` passes the same trait-level unit tests as the real client, using recorded fixtures.

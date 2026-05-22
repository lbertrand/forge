# S0004-B002: Anvil Discovery & PoC

## 1. OBJECTIVE
Evaluate and select a native Rust reasoning engine ("The Anvil") to replace external CLI runners, verified by a "Language Proof" on a non-Rust project.

## 2. TECHNICAL DESIGN

### 2.1 Engine Evaluation
Trial Rig, Goose, and Zerostack for industrial-grade tool calling and protocol enforcement.

### 2.2 The Language Proof
Verify the selected engine by executing a TDD pulse on a Python/Pytest project, proving that the native engine can reason about foreign stacks.

## 3. Implementation Plan (Tasks)

- **T05: Technical Evaluation**: Trial and select the native reasoning engine. (READY)
- **T06: Language Proof PoC**: Execute a native-engine pulse on a Python project. (PENDING)
- **T07: Way Forward Memorandum**: Finalize the selection and design for full integration. (PENDING)

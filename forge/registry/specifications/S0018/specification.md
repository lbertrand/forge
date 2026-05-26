# S0018: MacOS Packaging & Portable Distribution

## 1. STATEMENT OF INTENT
- INTENT: Distribute the Forge facility as a single, portable, zero-dependency binary for macOS.
- SCOPE: Standalone executable compiling, static linking dependencies, asset self-containment, and non-Rust project bootstrapping.
- GOAL: Eliminate dynamic library dependencies and host-system Rust toolchain requirements for Forge operations.

## 2. FUNCTIONAL REQUIREMENTS (EARS) (RE-19)

### 2.1 Static Linking & Portability
- Ubiquitous: The Forge SHALL use a vendored version of `libgit2` to eliminate dynamic linking dependencies on the host system.
- Ubiquitous: The Forge SHALL use `rustls` instead of native-tls/OpenSSL for all network operations to ensure binary portability across macOS versions.
- Ubiquitous: The resulting binary SHALL NOT require any non-standard macOS system libraries to execute.
- Ubiquitous: The Forge SHALL be functional as a single, standalone binary file that can be moved into the user's PATH without additional installation steps.

### 2.2 Asset Self-Containment
- Ubiquitous: The Forge SHALL embed all files in `forge/assets/` into the binary at compile-time using `rust-embed` or similar.
- Ubiquitous: The system SHALL bootstrap the facility structure using embedded assets without accessing the source Forge directory.

### 2.3 The Language Proof (Verification)
- Ubiquitous: The system SHALL be verified by successfully executing a task pulse on a project using a non-Rust technology stack (e.g., Python/Pytest) using the standalone binary.
- Ubiquitous: The system SHALL derive all technology stack verification and quality gate execution from the target project's `manifest.json`.

## 3. VERIFICATION-FIRST DESIGN (RE-20)

### 3.1 Edge Case Catalog
- Fresh Machine Bootstrap: GIVEN a macOS system without `rustc`, `cargo`, or the Forge source code, WHEN the Director runs the standalone `forge` binary in a new directory containing a non-Rust technology stack (e.g., Python), THEN the facility SHALL successfully initialize the `forge/registry` and verify the project-specific `stack`.
- Asset Versioning: GIVEN a binary compiled with Asset Set A, WHEN the source Forge assets are updated to Set B, THEN the standalone binary SHALL continue to use Set A until recompiled, maintaining internal consistency.

### 3.2 Provable Properties (Invariants)
- P-1 (BINARY-INTEGRITY): The hash of the embedded assets MUST be verifiable against the source assets at the time of compilation.
- P-2 (LINK-PURITY): `otool -L` on the resulting binary MUST NOT show any third-party dynamic libraries.

## 4. BOUNDARIES & CONSTRAINTS

### 4.1 Out-of-Scope (Non-Goals)
- Non-Goal: Support for non-macOS platforms (Windows/Linux static linking) in this specification.

### 4.2 Technical Constraints (RE-35)
- `rust-embed` crate: Used to embed assets into the binary.
- `git2` with `vendored` feature: Used to compile static `libgit2`.
- `rustls` library: Pure-Rust TLS implementation.

### 4.3 Architectural Rationale
- Selected Approach: Statically linked standalone binary with embedded assets.
- Alternatives Considered:
  - **Docker-based Distribution:** Rejected because it violates "Terminal-Native" and "Zero-Dependency" requirements.
  - **Homebrew Formula:** Deferred as it doesn't solve the static linking requirement natively.
- Expected Consequences:
  - Binary size will increase due to vendored libraries and embedded assets.
  - Stricter compile-time verification is needed.

## 5. TECHNICAL DEVIATIONS
- N/A

## 6. SUCCESS CRITERIA
- Standalone CLI binary executes cleanly and successfully passes the "Language Proof" on a Python/Pytest workspace without accessing local Rust toolchains or source assets.

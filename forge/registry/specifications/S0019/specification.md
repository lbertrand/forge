# S0019: MacOS Packaging & Portable Distribution

## 1. STATEMENT OF INTENT
To prove the Forge's language-agnosticism, the facility must be distributable as a single, portable, zero-dependency binary for macOS. This specification mandates the elimination of dynamic library dependencies and the self-containment of all facility assets (personas, schemas, protocol), enabling the Forge to bootstrap and operate on any project (e.g., Python, TypeScript, Go) without requiring a Rust toolchain.

## 2. RATIONALE
Current Forge operations are tethered to the source environment and Cargo-driven execution. To achieve the "Industrial Manufacturing" goal, the Forge must operate as a standalone "Scalpel" that can be dropped into any repository. Restricting the initial scope to macOS aligns with S0008 (Sandboxing) and simplifies the path to a verified "Language Proof."

## 3. REQUIREMENTS (EARS Syntax)

### 3.1 Static Linking & Portability
- **RE-1901 (STATIC-GIT)**: Ubiquitous: The Forge SHALL use a vendored version of `libgit2` to eliminate dynamic linking dependencies on the host system.
- **RE-1902 (STATIC-TLS)**: Ubiquitous: The Forge SHALL use `rustls` instead of native-tls/OpenSSL for all network operations to ensure binary portability across macOS versions.
- **RE-1903 (ZERO-DEP)**: Ubiquitous: The resulting binary SHALL NOT require any non-standard macOS system libraries to execute.
- **RE-1908 (SINGLE-BINARY)**: Ubiquitous: The Forge SHALL be functional as a single, standalone binary file that can be moved into the user's PATH without additional installation steps.

### 3.2 Asset Self-Containment
- **RE-1904 (EMBED-ASSETS)**: Ubiquitous: The Forge SHALL embed all files in `forge/assets/` into the binary at compile-time using `rust-embed` or similar.
- **RE-1905 (BOOTSTRAP-OFFLINE)**: State-driven: When the Director issues `forge init` in a fresh repository, the system SHALL bootstrap the facility structure using embedded assets without accessing the source Forge directory.

### 3.3 The Language Proof (Verification)
- **RE-1906 (FOREIGN-PROJECT)**: Ubiquitous: The system SHALL be verified by successfully executing a task pulse on a project using a non-Rust technology stack (e.g., Python/Pytest) using the standalone binary.
- **RE-1907 (MANIFEST-STACK)**: Ubiquitous: The system SHALL derive all technology stack verification and quality gate execution from the target project's `manifest.json`.

## 4. EDGE CASE CATALOG (BDD)

### 4.1 Fresh Machine Bootstrap
- **GIVEN** A macOS system without `rustc`, `cargo`, or the Forge source code
- **WHEN** The Director runs the standalone `forge` binary in a new directory containing a non-Rust technology stack (e.g., Python)
- **THEN** The facility SHALL successfully initialize the `forge/registry` and verify the project-specific `stack`.

### 4.2 Asset Versioning
- **GIVEN** A binary compiled with Asset Set A
- **WHEN** The source Forge assets are updated to Set B
- **THEN** The standalone binary SHALL continue to use Set A until recompiled, maintaining internal consistency.

## 5. PROVABLE PROPERTIES CATALOG (Invariants)
- **PROP-1901 (BINARY-INTEGRITY)**: The hash of the embedded assets MUST be verifiable against the source assets at the time of compilation.
- **PROP-1902 (LINK-PURITY)**: `otool -L` on the resulting binary MUST NOT show any third-party dynamic libraries.

## 6. ALTERNATIVES CONSIDERED
- **Docker-based Distribution**: Rejected. Violates the "Terminal-Native" and "Zero-Dependency" vision. Too much overhead for a CLI "Scalpel."
- **Homebrew Formula**: Deferred. Useful for distribution later, but does not solve the underlying static-linking requirement.

## 7. CONSEQUENCES
- Binary size will increase due to vendored libraries and embedded assets.
- Improved reliability across different macOS installations.
- Verified agnosticism through the "Language Proof."

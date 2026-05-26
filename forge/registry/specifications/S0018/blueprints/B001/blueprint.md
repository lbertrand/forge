# B001: MacOS Portable Distribution

## 1. OBJECTIVE
- INTENT: Support portable, zero-dependency distribution of the Forge on macOS, satisfying S0018.
- GOAL: Statically compile the binary with embedded assets and zero third-party dynamic library dependencies.

## 2. TECHNICAL DESIGN (RE-28, RE-29)

### 2.1 Architecture Overview
Isolate static compilation parameters and embedding wrapper inside `forge-core` and build configurations.

### 2.2 Interface Contracts (RE-29)
- `AssetProvider`:
  ```rust
  pub trait AssetProvider {
      fn get_asset(path: &str) -> Option<Vec<u8>>;
      fn list_assets() -> Vec<String>;
  }
  ```

### 2.3 I/O Boundary & Trait Abstractions (RE-28, RE-26)
- Asset Loading Boundary: Trait: `AssetProvider` | Real impl: `EmbeddedAssetProvider` (fallback to local files if present) | Test double: `MockAssetProvider`

### 2.4 Hyrum's Law Awareness
- Statically linked `libgit2` behaves identically to dynamic `libgit2` except for dynamic library load checks.

### 2.5 External Dependencies (RE-35)
- `rust-embed`: Embed personas/protocol.
- `git2` with `vendored`: Compile static `libgit2`.
- `rustls`: Statically linked TLS.

## 3. BDD SCENARIOS (RE-20)

### 3.1 Edge Case Catalog
- Missing Host Libraries: GIVEN a clean macOS installation without developer tools WHEN running the standalone `forge` binary THEN it SHALL start successfully without "Library not found" errors.
- Embedded Asset Override: GIVEN a standalone binary with embedded assets WHEN run in a directory where `forge/assets/` already exists THEN the system SHALL prioritize the local files for development/customization, falling back to embedded assets for missing files.

### 3.2 Provable Properties (Invariants)
- PROP-1 (BINARY-INTEGRITY): The hash of the embedded assets MUST be verifiable against the source assets at the time of compilation.
- PROP-2 (LINK-PURITY): `otool -L` on the resulting binary MUST NOT show any third-party dynamic libraries.

## 4. SUCCESS CRITERIA
- Executable binary statically compiles and operates with 0 third-party dynamic library dependencies.

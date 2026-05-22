# S0019-B001: MacOS Portable Distribution

## 1. Technical Design (ADR)

### 1.1 Context & Intent
To achieve the vision of a standalone "Scalpel" for software manufacturing, the Forge must be distributable as a single binary. This requires eliminating dynamic dependencies on `libgit2` and OpenSSL/native-tls, and embedding all runtime assets (personas, schemas, protocol) into the binary.

### 1.2 Decision: Static Linking
- **Veredored libgit2**: We will use the `vendored` feature of the `git2` crate to compile a static version of `libgit2` into the binary.
- **rustls**: We will replace `native-tls` (which relies on Security.framework/OpenSSL) with `rustls` for a pure-Rust TLS implementation, ensuring compatibility across macOS versions without library mismatch issues.

### 1.3 Decision: Asset Embedding
- **rust-embed**: We will use the `rust-embed` crate to include the `forge/assets/` directory (containing agents, schemas, and templates) and `GEMINI.md` / `forge/protocol.md` into the binary.
- **Bootstrap Logic**: The `forge init` command will be updated to detect if it's running from a standalone binary and, if so, extract the embedded assets to initialize a new project workspace.

### 1.4 Alternatives Considered
- **Dynamic Linking with RPATH**: Rejected. Too fragile and requires the user to manage library paths.
- **Download on First Run**: Rejected. Violates the "Offline-First" and "Zero-Dependency" requirements.

### 1.5 Consequences
- **Binary Size**: Expect a ~10-15MB increase in binary size.
- **Build Time**: Increased build time due to vendored library compilation.
- **Reliability**: significantly improved "drop-in" experience for non-Rust projects.

## 2. Traits & Interfaces

### 2.1 Asset Provider
```rust
pub trait AssetProvider {
    fn get_asset(path: &str) -> Option<Vec<u8>>;
    fn list_assets() -> Vec<String>;
}
```

## 3. Implementation Plan (Thin Slices)

- **T01: Static Dependencies**: Refactor `Cargo.toml` to enable `vendored` features and switch to `rustls`. Verify via `otool -L`.
- **T02: Asset Embedding**: Implement `rust-embed` wrapper in `forge-core` and embed personas/protocol.
- **T03: Offline Bootstrap**: Update `init` logic to use embedded assets when the source directory is unavailable.
- **T04: Language Proof**: Execute a TDD pulse on a Python project using the standalone binary.

## 4. Edge Case Catalog (BDD)

### 4.1 Missing Host Libraries
- **GIVEN** A clean macOS installation without developer tools
- **WHEN** Running the standalone `forge` binary
- **THEN** It SHALL start successfully without "Library not found" errors.

### 4.2 Embedded Asset Override
- **GIVEN** A standalone binary with embedded assets
- **WHEN** Run in a directory where `forge/assets/` already exists
- **THEN** The system SHALL prioritize the local files for development/customization, falling back to embedded assets for missing files.

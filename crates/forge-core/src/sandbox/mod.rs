pub mod profile;
pub use profile::SandboxProfile;

/// Test harness. Gated so it never reaches a release build, but reachable from
/// other crates' tests through the `test-support` feature.
#[cfg(any(test, feature = "test-support"))]
mod harness;
#[cfg(any(test, feature = "test-support"))]
pub use harness::{MockCliGuard, Sandbox};

#[cfg(test)]
mod tests;

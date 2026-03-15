pub mod role;
pub mod status;
pub mod phase;

pub use self::role::AgentRole;
pub use self::status::{TaskStatus, BlueprintStatus};
pub use self::phase::ProjectPhase;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod property_tests;
#[cfg(kani)]
mod proofs;

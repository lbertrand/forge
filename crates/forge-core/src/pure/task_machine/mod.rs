pub mod phase;
pub mod role;
pub mod status;

pub use self::phase::ProjectPhase;
pub use self::role::AgentRole;
pub use self::status::{BlueprintStatus, SpecificationStatus, TaskStatus, VisionStatus};

#[cfg(kani)]
mod proofs;
#[cfg(test)]
mod property_tests;
#[cfg(test)]
mod tests;

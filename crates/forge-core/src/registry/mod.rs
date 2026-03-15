pub mod blueprint;
pub mod manifest;
pub mod pulse;
pub mod task;
pub mod utils;

pub use crate::pure::task_machine::{AgentRole, BlueprintStatus, ProjectPhase, TaskStatus};
pub use self::blueprint::{Blueprint, read_blueprint, write_blueprint};
pub use self::manifest::{Manifest, SpecificationEntry, FacilityConfig, TechnologyStack, StackDependency, PurityConfig, RetentionPolicy, read_manifest, write_manifest};
pub use self::pulse::{TaskPulse, Lease, PulseContext, Checkpoint, Lesson, Finding, ReviewPackage, ErrorContext};
pub use self::task::{Task, read_task, write_task};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod stress_tests;
#[cfg(test)]
mod property_tests;

pub mod blueprint;
pub mod crisis;
pub mod manifest;
pub mod pulse;
pub mod specification;
pub mod task;
pub mod utils;

pub use self::blueprint::{Blueprint, get_blueprint_data, read_blueprint, write_blueprint};
pub use self::crisis::{
    Crisis, DependencyAnalysis, ImplementationState, VerificationCheck, patch_crisis, read_crisis,
    write_crisis,
};
pub use self::manifest::{
    BlueprintEntry, FacilityConfig, GateDefinition, Manifest, ModularityConfig, PurityConfig,
    RetentionPolicy, SpecificationEntry, StackDependency, TechnologyStack, patch_manifest,
    read_manifest, write_manifest,
};
pub use self::pulse::{
    Checkpoint, ErrorContext, Finding, Lease, Lesson, PulseContext, ReviewPackage, TaskPulse,
};
pub use self::specification::{read_specification, write_specification};
pub use self::task::{
    Task, commit_task_promotion, patch_task, read_task, transition_task, write_task,
};
pub use crate::pure::task_machine::{AgentRole, BlueprintStatus, ProjectPhase, TaskStatus};

#[cfg(test)]
mod property_tests;
#[cfg(test)]
mod schema_tests;
#[cfg(test)]
mod stress_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod transition_tests;

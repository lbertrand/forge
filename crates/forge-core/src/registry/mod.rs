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
    RetentionPolicy, SpecificationEntry, StackDependency, TaskEntry, TechnologyStack,
    commit_manifest, patch_manifest, read_manifest, write_manifest,
};
pub use self::pulse::{ErrorContext, FindingLogEntry, FindingType, Lease, PulseContext, TaskPulse};
pub use self::specification::{read_specification, write_specification};
pub use self::task::{
    Task, commit_task_promotion, get_task_phase, get_task_status, read_task, read_task_definition,
    transition_task, write_task, write_task_definition,
};
pub use crate::pure::task_machine::{
    AgentRole, BlueprintStatus, ProjectPhase, PulsePhase, TaskStatus,
};

#[cfg(test)]
mod coverage_tests;
#[cfg(test)]
mod fallback_tests;
#[cfg(test)]
mod hardening_tests;
#[cfg(test)]
mod property_tests;
#[cfg(test)]
mod schema_tests;
#[cfg(test)]
mod status_tests;
#[cfg(test)]
mod stress_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod transition_tests;
#[cfg(test)]
mod truth_chain_tests;

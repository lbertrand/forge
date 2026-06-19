pub mod blueprint;
pub mod crisis;
pub mod manifest;
pub mod migration;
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
pub use self::migration::{MigrationEngine, SchemaMigration};
pub use self::pulse::{ErrorContext, FindingLogEntry, FindingType, Lease, PulseContext, TaskPulse};
pub use self::specification::{read_specification, write_specification};
pub use self::task::{
    Task, commit_task_promotion, get_task_phase, get_task_status, get_task_status_and_phase_ext,
    get_task_status_ext, read_task, read_task_definition, read_task_ext, transition_task,
    write_task, write_task_definition,
};
pub use crate::pure::task_machine::{
    AgentRole, BlueprintStatus, ProjectPhase, PulsePhase, TaskStatus,
};

#[cfg(test)]
mod formalization_tests;
#[cfg(test)]
mod manifest_tests;
#[cfg(test)]
mod migration_tests;
#[cfg(test)]
mod property_tests;
#[cfg(test)]
mod pulse_tests;
#[cfg(test)]
mod registry_concurrency_tests;
#[cfg(test)]
mod registry_io_tests;
#[cfg(test)]
mod registry_status_tests;
#[cfg(test)]
mod registry_transition_tests;

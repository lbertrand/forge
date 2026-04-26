pub mod metrics;
pub mod modularity;
pub mod protocol;
pub mod purity;
pub mod schema;
pub mod specification;

pub use self::metrics::{CoverageReport, CoverageValidator, MutationReport, MutationValidator};
pub use self::modularity::{ModularityReport, ModularityValidator};
pub use self::protocol::ProtocolValidator;
pub use self::purity::PurityValidator;
pub use self::schema::SchemaValidator;
pub use self::specification::{SpecificationValidator, ValidationReport};

#[cfg(test)]
mod resilience_tests;
#[cfg(test)]
mod tests;

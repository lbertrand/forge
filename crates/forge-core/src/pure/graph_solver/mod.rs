pub mod engine;
pub mod merge_ordering;
pub mod resolver;

pub use self::engine::StatusEngine;
pub use self::resolver::DependencyResolver;

use crate::pure::task_machine::TaskStatus;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct ResolverTask {
    pub id: String,
    pub status: TaskStatus,
    pub depends_on: Vec<String>,
    pub blocks: Vec<String>,
    pub specification: String,
    pub blueprint: String,
}

#[cfg(kani)]
#[cfg_attr(mutants, mutants::skip)]
mod proofs;
#[cfg(test)]
mod property_tests;
#[cfg(test)]
mod tests;

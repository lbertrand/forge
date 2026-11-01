//! Side-effect-free computation. Calling anything here and discarding the result
//! is always a mistake, so `must_use_candidate` is enabled for this module alone
//! rather than workspace-wide.
#![warn(clippy::must_use_candidate)]

pub mod audit;
pub mod clock;
pub mod ears_parser;
pub mod error_classification;
pub mod file_system;
pub mod graph_solver;
pub mod identity;
pub mod json_patch;
pub mod merge_engine;
#[cfg(test)]
mod merge_engine_tests;
pub mod migration;
pub mod model_resolution;
pub mod referential_integrity;
pub mod task_machine;
pub mod task_markdown;

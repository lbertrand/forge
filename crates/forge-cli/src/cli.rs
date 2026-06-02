use clap::{Parser, Subcommand};

#[derive(Parser, Debug, Clone)]
#[command(
    author,
    version,
    about,
    long_about = "The Forge CLI is an autonomous software manufacturing facility.\n\nNote: Task integration (merging) is fully autonomous and handled by the Integrator persona following Human-in-the-Loop (HITL) approval. There is no manual 'merge' command."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum FurnaceCommands {
    /// Start the MCP Server (The Furnace)
    Start,
    /// Stop any existing background Furnace process
    Stop,
}

#[derive(Subcommand, Debug, Clone)]
pub enum Commands {
    /// Initialize a new Forge project
    Init,
    /// Manage the MCP Server (The Furnace)
    Furnace {
        #[command(subcommand)]
        command: FurnaceCommands,
    },
    /// Report the current status of the Forge
    Status,
    /// Initiate the Vision Phase (spawning the Analyst)
    Vision,
    /// Transition to the Planning Phase (spawning the Planner)
    Plan {
        /// The Specification ID to plan (e.g., S0001)
        specification_id: Option<String>,
    },
    /// Activate the Facility Governor to autonomously manage implementation
    Work,
    /// Synchronize existing projects with the latest facility assets
    Update,
    /// Interactively manage the specification production schedule
    Priority,
}

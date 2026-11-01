use clap::{Parser, Subcommand};

#[derive(Parser, Debug, Clone)]
#[command(
    name = "forge",
    author,
    version,
    about,
    long_about = "The Forge CLI is an autonomous software manufacturing facility."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum FurnaceCommands {
    /// Start the MCP Server (The Furnace)
    Start {
        /// Optional server address (e.g. 127.0.0.1:3000)
        #[arg(long)]
        addr: Option<String>,
    },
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
    /// Interactively explore specifications, blueprints, and tasks
    Explore {
        /// Optional specification ID to inspect directly (e.g., S0004)
        specification_id: Option<String>,
        /// Include verified and deprecated specifications
        #[arg(long, short)]
        all: bool,
    },
}

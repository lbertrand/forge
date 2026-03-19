use clap::{Parser, Subcommand};

#[derive(Parser, Debug, Clone)]
#[command(author, version, about, long_about = None)]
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
    /// Synchronize Specifications and Blueprints with the Registry
    Sync,
    /// Report the current status of the Forge
    Status,
    /// Initiate the Vision Phase (spawning the Analyst)
    Vision,
    /// Transition to the Planning Phase (spawning the Planner)
    Plan,
    /// Activate the Facility Governor to autonomously manage implementation
    Work {
        /// Run in non-interactive mode, bypassing confirmation prompts
        #[arg(short, long)]
        continuous: bool,
        /// Maximum number of pulses to execute (useful for automation/testing)
        #[arg(long)]
        max_pulses: Option<u32>,
        /// Maximum number of agent delegations per task pulse
        #[arg(long, default_value = "50")]
        max_agents_per_pulse: u32,
        /// Maximum number of tasks to execute concurrently
        #[arg(long, default_value = "1")]
        max_concurrent_tasks: usize,
    },
    /// Initiate the Quality Gate phase (spawning the Chief)
    Review,
    /// Integrate approved tasks into the main branch
    Merge,
    /// Synchronize existing projects with the latest facility assets
    Update,
    /// Interactively manage the specification production schedule
    Priority,
}

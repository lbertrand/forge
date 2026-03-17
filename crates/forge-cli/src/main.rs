use anyhow::Result;
use forge_cli::main_with_args;

#[tokio::main]
async fn main() -> Result<()> {
    main_with_args(std::env::args()).await
}

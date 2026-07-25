use anyhow::Result;
use forge_cli::main_with_args;

#[tokio::main]
async fn main() -> Result<()> {
    if let Err(err) = main_with_args(std::env::args()).await {
        if let Some(clap_err) = err.downcast_ref::<clap::Error>() {
            clap_err.exit();
        }
        return Err(err);
    }
    Ok(())
}

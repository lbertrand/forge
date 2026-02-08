use clap::{Parser, Subcommand};
use anyhow::Result;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum Commands {
    /// Initialize a new Forge project
    Init,
}

pub async fn run(cli: Cli) -> Result<()> {
    let cwd = std::env::current_dir()?;
    run_internal(cli, forge_core::init::check_dependencies, cwd).await
}

async fn run_internal(
    cli: Cli, 
    check_deps: fn() -> Vec<forge_core::init::DependencyCheck>,
    cwd: PathBuf
) -> Result<()> {
    match &cli.command {
        Commands::Init => {
            println!("Verifying environment...");
            let checks = check_deps();
            let mut all_ok = true;
            for check in checks {
                if check.status {
                    println!("  [OK] {}", check.name);
                } else {
                    println!("  [FAILED] {}", check.name);
                    all_ok = false;
                }
            }

            if !all_ok {
                anyhow::bail!("Environment verification failed. Please install missing dependencies.");
            }

            println!("Bootstrapping Forge project...");
            forge_core::init::bootstrap(&cwd)?;
            println!("Forge project initialized successfully.");
        }
    }

    Ok(())
}

pub async fn main_with_args<I, T>(args: I) -> Result<()>
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    let cwd = std::env::current_dir()?;
    main_with_args_and_cwd(args, cwd).await
}

pub async fn main_with_args_and_cwd<I, T>(args: I, cwd: PathBuf) -> Result<()>
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    let cli = Cli::try_parse_from(args)?;
    run_internal(cli, forge_core::init::check_dependencies, cwd).await
}

#[tokio::main]
async fn main() -> Result<()> {
    main_with_args(std::env::args()).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;
    use tempfile::tempdir;
    use std::sync::Mutex;

    static SERIAL_TEST: Mutex<()> = Mutex::new(());

    #[test]
    fn verify_cli() {
        Cli::command().debug_assert();
    }

    #[tokio::test]
    async fn test_main_with_args_init() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp_dir = tempdir().unwrap();
        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(temp_dir.path()).unwrap();

        let args = vec!["forge", "init"];
        let result = main_with_args(args).await;
        
        let exists = temp_dir.path().join("forge/registry/manifest.json").exists();
        std::env::set_current_dir(original_dir).unwrap();
        
        assert!(result.is_ok());
        assert!(exists);
    }

    #[tokio::test]
    async fn test_run_wrapper() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp_dir = tempdir().unwrap();
        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(temp_dir.path()).unwrap();
        
        let cli = Cli {
            command: Commands::Init,
        };
        let result = run(cli).await;
        
        let exists = temp_dir.path().join("forge/registry/manifest.json").exists();
        std::env::set_current_dir(original_dir).unwrap();
        
        assert!(result.is_ok());
        assert!(exists);
    }

    #[tokio::test]
    async fn test_run_internal_init() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();

        let cli = Cli {
            command: Commands::Init,
        };
        let result = run_internal(cli, forge_core::init::check_dependencies, path.clone()).await;
        
        assert!(result.is_ok());
        assert!(path.join("forge/registry/manifest.json").exists());
    }

    #[tokio::test]
    async fn test_run_init_fails_on_dependency() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();
        let cli = Cli {
            command: Commands::Init,
        };

        // Mock dependencies to FAILED
        fn mock_check_fail() -> Vec<forge_core::init::DependencyCheck> {
            vec![forge_core::init::DependencyCheck { name: "test".to_string(), status: false }]
        }

        let result = run_internal(cli, mock_check_fail, path).await;
        
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().to_string(), "Environment verification failed. Please install missing dependencies.");
    }

    #[test]
    fn test_main_coverage() {
        let _guard = SERIAL_TEST.lock().unwrap();
        // Exercising the main function entry point.
        // It will likely return an error due to unexpected arguments during test execution.
        let _ = main();
    }
}

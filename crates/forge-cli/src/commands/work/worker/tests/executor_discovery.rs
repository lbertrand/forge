use crate::commands::work::worker::executor::CLIProvider;
use std::fs::{File, create_dir_all};
use tempfile::tempdir;

mod when_discovering_cli_provider {
    use super::*;

    #[tokio::test]
    async fn should_discover_local_agy_binary_from_project_root() {
        let temp_dir = tempdir().unwrap();
        let bin_dir = temp_dir.path().join("bin");
        create_dir_all(&bin_dir).unwrap();
        let agy_path = bin_dir.join("agy");
        File::create(&agy_path).unwrap();

        let provider = CLIProvider::discover_from_root(temp_dir.path());
        assert_eq!(
            provider,
            CLIProvider::new(agy_path.to_string_lossy().to_string())
        );
    }

    #[tokio::test]
    async fn should_discover_local_other_cli_binary_from_project_root() {
        let temp_dir = tempdir().unwrap();
        let bin_dir = temp_dir.path().join("bin");
        create_dir_all(&bin_dir).unwrap();
        let other_path = bin_dir.join("other-cli");
        File::create(&other_path).unwrap();

        let provider = CLIProvider::discover_from_root(temp_dir.path());
        assert_eq!(
            provider,
            CLIProvider::new(other_path.to_string_lossy().to_string())
        );
    }

    #[tokio::test]
    async fn should_fall_back_when_no_local_binary_exists() {
        let temp_dir = tempdir().unwrap();
        let provider = CLIProvider::discover_from_root(temp_dir.path());
        assert_eq!(provider.bin_path(), "agy");
    }
}

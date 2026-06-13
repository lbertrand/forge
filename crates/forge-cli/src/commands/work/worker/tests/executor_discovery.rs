use crate::commands::work::worker::executor::CLIProvider;
use forge_core::test_utils::SERIAL_TEST;
use std::env;
use std::fs::File;
use tempfile::tempdir;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

// Helper to save and restore environment safely
struct EnvGuard {
    antigravity_binary: Option<String>,
    gemini_binary: Option<String>,
    path_env: Option<String>,
    force_cli: Option<String>,
}

impl EnvGuard {
    fn new() -> Self {
        Self {
            antigravity_binary: env::var("FORGE_AGY_BINARY").ok(),
            gemini_binary: env::var("FORGE_GEMINI_BINARY").ok(),
            path_env: env::var("PATH").ok(),
            force_cli: env::var("FORGE_FORCE_CLI").ok(),
        }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        unsafe {
            if let Some(value) = &self.antigravity_binary {
                env::set_var("FORGE_AGY_BINARY", value);
            } else {
                env::remove_var("FORGE_AGY_BINARY");
            }
            if let Some(value) = &self.gemini_binary {
                env::set_var("FORGE_GEMINI_BINARY", value);
            } else {
                env::remove_var("FORGE_GEMINI_BINARY");
            }
            if let Some(value) = &self.path_env {
                env::set_var("PATH", value);
            } else {
                env::remove_var("PATH");
            }
            if let Some(value) = &self.force_cli {
                env::set_var("FORGE_FORCE_CLI", value);
            } else {
                env::remove_var("FORGE_FORCE_CLI");
            }
        }
    }
}

mod when_discovering_cli_provider {
    use super::*;

    #[tokio::test]
    async fn should_prioritize_forced_antigravity() {
        let _lock = SERIAL_TEST.lock().await.unwrap();
        let _guard = EnvGuard::new();

        unsafe {
            env::set_var("FORGE_FORCE_CLI", "agy");
            env::set_var("FORGE_AGY_BINARY", "/force/agy/bin");
            env::set_var("FORGE_GEMINI_BINARY", "/other/gemini/bin");
            env::remove_var("PATH");
        }

        let provider = CLIProvider::discover();
        assert_eq!(
            provider,
            CLIProvider::Antigravity("/force/agy/bin".to_string())
        );
    }

    #[tokio::test]
    async fn should_prioritize_forced_gemini() {
        let _lock = SERIAL_TEST.lock().await.unwrap();
        let _guard = EnvGuard::new();

        unsafe {
            env::set_var("FORGE_FORCE_CLI", "gemini");
            env::set_var("FORGE_GEMINI_BINARY", "/force/gemini/bin");
            env::set_var("FORGE_AGY_BINARY", "/other/agy/bin");
            env::remove_var("PATH");
        }

        let provider = CLIProvider::discover();
        assert_eq!(
            provider,
            CLIProvider::Gemini("/force/gemini/bin".to_string())
        );
    }

    #[tokio::test]
    async fn should_fall_through_when_force_value_is_invalid() {
        let _lock = SERIAL_TEST.lock().await.unwrap();
        let _guard = EnvGuard::new();

        unsafe {
            env::set_var("FORGE_FORCE_CLI", "invalid-value");
            env::set_var("FORGE_AGY_BINARY", "/fallback/agy/bin");
            env::remove_var("PATH");
        }

        let provider = CLIProvider::discover();
        assert_eq!(
            provider,
            CLIProvider::Antigravity("/fallback/agy/bin".to_string())
        );
    }

    #[tokio::test]
    async fn should_be_case_insensitive_when_forcing_cli() {
        let _lock = SERIAL_TEST.lock().await.unwrap();
        let _guard = EnvGuard::new();

        unsafe {
            env::set_var("FORGE_FORCE_CLI", "ANTIGRAVITY");
            env::set_var("FORGE_AGY_BINARY", "/force/agy/bin");
        }

        let provider = CLIProvider::discover();
        assert_eq!(
            provider,
            CLIProvider::Antigravity("/force/agy/bin".to_string())
        );
    }

    #[tokio::test]
    async fn should_use_forge_agy_binary_environment_variable() {
        let _lock = SERIAL_TEST.lock().await.unwrap();
        let _guard = EnvGuard::new();

        unsafe {
            env::remove_var("FORGE_FORCE_CLI");
            env::set_var("FORGE_AGY_BINARY", "/custom/agy/bin");
            env::remove_var("PATH");
            env::remove_var("FORGE_GEMINI_BINARY");
        }

        let provider = CLIProvider::discover();
        assert_eq!(
            provider,
            CLIProvider::Antigravity("/custom/agy/bin".to_string())
        );
    }

    #[tokio::test]
    async fn should_use_agy_binary_found_in_path() {
        let _lock = SERIAL_TEST.lock().await.unwrap();
        let _guard = EnvGuard::new();

        unsafe {
            env::remove_var("FORGE_FORCE_CLI");
            env::remove_var("FORGE_AGY_BINARY");
            env::remove_var("FORGE_GEMINI_BINARY");
        }

        let temp_dir = tempdir().unwrap();
        let antigravity_path = temp_dir.path().join("agy");
        File::create(&antigravity_path).unwrap();

        #[cfg(unix)]
        std::fs::set_permissions(&antigravity_path, std::fs::Permissions::from_mode(0o755))
            .unwrap();

        unsafe {
            env::set_var("PATH", temp_dir.path());
        }

        let provider = CLIProvider::discover();
        assert_eq!(provider, CLIProvider::Antigravity("agy".to_string()));
    }

    #[tokio::test]
    async fn should_use_forge_gemini_binary_environment_variable() {
        let _lock = SERIAL_TEST.lock().await.unwrap();
        let _guard = EnvGuard::new();

        unsafe {
            env::remove_var("FORGE_FORCE_CLI");
            env::remove_var("FORGE_AGY_BINARY");
        }

        let temp_dir = tempdir().unwrap();
        unsafe {
            env::set_var("PATH", temp_dir.path()); // No agy in path
            env::set_var("FORGE_GEMINI_BINARY", "/custom/gemini/bin");
        }

        let provider = CLIProvider::discover();
        assert_eq!(
            provider,
            CLIProvider::Gemini("/custom/gemini/bin".to_string())
        );
    }

    #[tokio::test]
    async fn should_fall_back_to_gemini_when_nothing_else_is_found() {
        let _lock = SERIAL_TEST.lock().await.unwrap();
        let _guard = EnvGuard::new();

        unsafe {
            env::remove_var("FORGE_FORCE_CLI");
            env::remove_var("FORGE_AGY_BINARY");
            env::remove_var("FORGE_GEMINI_BINARY");
        }

        let temp_dir = tempdir().unwrap();
        unsafe {
            env::set_var("PATH", temp_dir.path()); // No agy in path
        }

        let provider = CLIProvider::discover();
        assert_eq!(provider, CLIProvider::Gemini("gemini".to_string()));
    }
}

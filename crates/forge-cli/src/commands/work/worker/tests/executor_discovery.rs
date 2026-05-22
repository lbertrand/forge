use crate::commands::work::worker::executor::CLIProvider;
use forge_core::test_utils::SERIAL_TEST;
use std::env;
use std::fs::File;
use tempfile::tempdir;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

// Helper to save and restore environment safely
struct EnvGuard {
    agy: Option<String>,
    gemini: Option<String>,
    path: Option<String>,
}

impl EnvGuard {
    fn new() -> Self {
        Self {
            agy: env::var("FORGE_AGY_BINARY").ok(),
            gemini: env::var("FORGE_GEMINI_BINARY").ok(),
            path: env::var("PATH").ok(),
        }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        unsafe {
            if let Some(val) = &self.agy {
                env::set_var("FORGE_AGY_BINARY", val);
            } else {
                env::remove_var("FORGE_AGY_BINARY");
            }
            if let Some(val) = &self.gemini {
                env::set_var("FORGE_GEMINI_BINARY", val);
            } else {
                env::remove_var("FORGE_GEMINI_BINARY");
            }
            if let Some(val) = &self.path {
                env::set_var("PATH", val);
            } else {
                env::remove_var("PATH");
            }
        }
    }
}

#[tokio::test]
async fn test_discovery_priority_1_forge_agy_binary() {
    let _lock = SERIAL_TEST.lock().await.unwrap();
    let _guard = EnvGuard::new();

    unsafe {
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
async fn test_discovery_priority_2_agy_in_path() {
    let _lock = SERIAL_TEST.lock().await.unwrap();
    let _guard = EnvGuard::new();

    unsafe {
        env::remove_var("FORGE_AGY_BINARY");
        env::remove_var("FORGE_GEMINI_BINARY");
    }

    let dir = tempdir().unwrap();
    let agy_path = dir.path().join("agy");
    File::create(&agy_path).unwrap();

    #[cfg(unix)]
    std::fs::set_permissions(&agy_path, std::fs::Permissions::from_mode(0o755)).unwrap();

    unsafe {
        env::set_var("PATH", dir.path());
    }

    let provider = CLIProvider::discover();
    assert_eq!(provider, CLIProvider::Antigravity("agy".to_string()));
}

#[tokio::test]
async fn test_discovery_priority_3_forge_gemini_binary() {
    let _lock = SERIAL_TEST.lock().await.unwrap();
    let _guard = EnvGuard::new();

    unsafe {
        env::remove_var("FORGE_AGY_BINARY");
    }

    let dir = tempdir().unwrap();
    unsafe {
        env::set_var("PATH", dir.path()); // No agy in path
        env::set_var("FORGE_GEMINI_BINARY", "/custom/gemini/bin");
    }

    let provider = CLIProvider::discover();
    assert_eq!(
        provider,
        CLIProvider::Gemini("/custom/gemini/bin".to_string())
    );
}

#[tokio::test]
async fn test_discovery_priority_4_gemini_fallback() {
    let _lock = SERIAL_TEST.lock().await.unwrap();
    let _guard = EnvGuard::new();

    unsafe {
        env::remove_var("FORGE_AGY_BINARY");
        env::remove_var("FORGE_GEMINI_BINARY");
    }

    let dir = tempdir().unwrap();
    unsafe {
        env::set_var("PATH", dir.path()); // No agy in path
    }

    let provider = CLIProvider::discover();
    assert_eq!(provider, CLIProvider::Gemini("gemini".to_string()));
}

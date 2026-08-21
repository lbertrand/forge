use rust_embed::RustEmbed;
use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};
use std::path::Path;

#[derive(RustEmbed)]
#[folder = "../../forge/assets/"]
pub struct EmbeddedAssets;

/// Trait defining the asset provider contract (RE-29)
pub trait AssetProvider {
    fn get_asset(&self, path: &str) -> Option<Vec<u8>>;
    fn list_assets(&self) -> Vec<String>;
}

/// Real implementation of `AssetProvider` supporting local file overrides (RE-28, RE-26)
#[derive(Debug, Clone, Copy, Default)]
pub struct EmbeddedAssetProvider;

impl EmbeddedAssetProvider {
    pub fn get_asset_from_path(path: &str) -> Option<Vec<u8>> {
        let clean_path = path.strip_prefix("forge/assets/").unwrap_or(path);

        // 1. Prioritize local files for development/customization
        let local_path = Path::new("forge/assets").join(clean_path);
        if local_path.is_file() {
            return std::fs::read(&local_path).ok();
        }

        let direct_path = Path::new(path);
        if direct_path.is_file() {
            return std::fs::read(direct_path).ok();
        }

        // 2. Fall back to embedded storage
        EmbeddedAssets::get(clean_path).map(|f| f.data.into_owned())
    }

    pub fn list_assets_all() -> Vec<String> {
        let mut set = BTreeSet::new();
        for file in EmbeddedAssets::iter() {
            set.insert(file.to_string());
        }

        let local_dir = Path::new("forge/assets");
        if local_dir.is_dir() {
            for entry in walkdir::WalkDir::new(local_dir)
                .into_iter()
                .filter_map(std::result::Result::ok)
            {
                if entry.file_type().is_file() {
                    let rel_result = entry.path().strip_prefix(local_dir);
                    if let Ok(rel) = rel_result {
                        set.insert(rel.to_string_lossy().to_string());
                    }
                }
            }
        }
        set.into_iter().collect()
    }
}

impl AssetProvider for EmbeddedAssetProvider {
    fn get_asset(&self, path: &str) -> Option<Vec<u8>> {
        Self::get_asset_from_path(path)
    }

    fn list_assets(&self) -> Vec<String> {
        Self::list_assets_all()
    }
}

/// Mock implementation of `AssetProvider` for unit testing (RE-28, RE-26)
#[cfg(test)]
#[derive(Debug, Clone, Default)]
pub struct MockAssetProvider {
    assets: std::collections::HashMap<String, Vec<u8>>,
}

#[cfg(test)]
impl MockAssetProvider {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_asset(mut self, path: impl Into<String>, content: impl Into<Vec<u8>>) -> Self {
        self.assets.insert(path.into(), content.into());
        self
    }

    pub fn add_asset(&mut self, path: impl Into<String>, content: impl Into<Vec<u8>>) {
        self.assets.insert(path.into(), content.into());
    }
}

#[cfg(test)]
impl AssetProvider for MockAssetProvider {
    fn get_asset(&self, path: &str) -> Option<Vec<u8>> {
        let clean_path = path.strip_prefix("forge/assets/").unwrap_or(path);
        self.assets
            .get(path)
            .cloned()
            .or_else(|| self.assets.get(clean_path).cloned())
    }

    fn list_assets(&self) -> Vec<String> {
        let mut list: Vec<String> = self.assets.keys().cloned().collect();
        list.sort();
        list
    }
}

/// Asset binary integrity verification helpers (PROP-1)
pub fn hash_asset(data: &[u8]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    data.hash(&mut hasher);
    hasher.finish()
}

pub fn compute_embedded_assets_hash() -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let mut keys: Vec<String> = EmbeddedAssets::iter().map(|s| s.to_string()).collect();
    keys.sort();
    for key in keys {
        key.hash(&mut hasher);
        if let Some(file) = EmbeddedAssets::get(&key) {
            file.data.hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// Helper to extract embedded binary assets into a workspace directory (RE-55)
#[derive(Debug, Clone, Copy, Default)]
pub struct AssetExtractor;

impl AssetExtractor {
    pub fn extract_all(target_dir: &Path) -> anyhow::Result<()> {
        let assets_dir = target_dir.join("forge/assets");
        std::fs::create_dir_all(&assets_dir)?;

        for file in EmbeddedAssets::iter() {
            if let Some(content) = EmbeddedAssets::get(&file) {
                let out_path = assets_dir.join(file.as_ref());
                if let Some(parent) = out_path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(out_path, &content.data)?;
            }
        }
        Ok(())
    }
}

pub struct AssetManager;

impl AssetManager {
    /// Gets the content of an embedded asset as a String if it exists.
    pub fn get_content(path: &str) -> Option<String> {
        EmbeddedAssetProvider::get_asset_from_path(path)
            .and_then(|bytes| String::from_utf8(bytes).ok())
    }

    /// Gets the persona content from the embedded storage.
    pub fn get_persona(name: &str) -> Option<String> {
        let path = format!("agents/{name}.md");
        Self::get_content(&path)
    }

    /// Gets the protocol markdown content.
    pub fn get_protocol() -> Option<String> {
        Self::get_content("protocol.md")
    }

    /// Gets the schema json content.
    pub fn get_schema(name: &str) -> Option<String> {
        let path = format!("schemas/{name}.json");
        Self::get_content(&path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_load_embedded_persona_successfully() {
        let content = AssetManager::get_persona("smith");
        assert!(content.is_some());
        let content = content.unwrap();
        assert!(content.contains("SMITH"));
    }

    #[test]
    fn should_load_embedded_protocol_successfully() {
        let content = AssetManager::get_protocol();
        assert!(content.is_some());
        let content = content.unwrap();
        assert!(content.contains("FORGE PRODUCTION PROTOCOL"));
    }

    #[test]
    fn should_load_embedded_schema_successfully() {
        let content = AssetManager::get_schema("manifest");
        assert!(content.is_some());
        let content = content.unwrap();
        assert!(content.contains("schema_version"));
    }

    #[test]
    fn should_return_none_for_non_existent_asset() {
        assert!(AssetManager::get_content("does_not_exist.txt").is_none());
        assert!(AssetManager::get_persona("non_existent_persona").is_none());
        assert!(AssetManager::get_schema("non_existent_schema").is_none());
    }

    #[test]
    fn should_work_with_embedded_asset_provider_trait() {
        let provider = EmbeddedAssetProvider;
        let asset = provider.get_asset("agents/smith.md");
        assert!(asset.is_some());
        let content = String::from_utf8(asset.unwrap()).unwrap();
        assert!(content.contains("SMITH"));

        let assets_list = provider.list_assets();
        assert!(assets_list.contains(&"agents/smith.md".to_string()));
        assert!(assets_list.contains(&"protocol.md".to_string()));
    }

    #[test]
    fn should_work_with_mock_asset_provider() {
        let mock = MockAssetProvider::new()
            .with_asset("protocol.md", "MOCK PROTOCOL")
            .with_asset("agents/smith.md", "MOCK SMITH");

        assert_eq!(
            mock.get_asset("protocol.md"),
            Some("MOCK PROTOCOL".as_bytes().to_vec())
        );
        assert_eq!(
            mock.get_asset("forge/assets/agents/smith.md"),
            Some("MOCK SMITH".as_bytes().to_vec())
        );
        assert!(mock.get_asset("missing.txt").is_none());

        let list = mock.list_assets();
        assert_eq!(list, vec!["agents/smith.md", "protocol.md"]);
    }

    #[test]
    fn should_verify_binary_integrity_and_asset_hashes() {
        let hash1 = compute_embedded_assets_hash();
        let hash2 = compute_embedded_assets_hash();
        assert_ne!(hash1, 0);
        assert_eq!(hash1, hash2);

        let data = b"test asset data";
        let asset_h1 = hash_asset(data);
        let asset_h2 = hash_asset(data);
        assert_eq!(asset_h1, asset_h2);
        assert_eq!(asset_h1, asset_h2_same(data));
    }

    fn asset_h2_same(data: &[u8]) -> u64 {
        hash_asset(data)
    }

    #[test]
    fn should_prioritize_local_asset_override_when_present() {
        let temp_dir = tempfile::tempdir().unwrap();
        let original_dir = std::env::current_dir().unwrap();

        std::env::set_current_dir(temp_dir.path()).unwrap();
        let local_asset_dir = temp_dir.path().join("forge/assets/agents");
        std::fs::create_dir_all(&local_asset_dir).unwrap();
        std::fs::write(local_asset_dir.join("smith.md"), "OVERRIDDEN SMITH").unwrap();

        let provider = EmbeddedAssetProvider;
        let content = provider.get_asset("agents/smith.md").unwrap();
        assert_eq!(String::from_utf8(content).unwrap(), "OVERRIDDEN SMITH");

        // Fallback to embedded when file is missing locally
        let protocol = provider.get_asset("protocol.md").unwrap();
        assert!(
            String::from_utf8(protocol)
                .unwrap()
                .contains("FORGE PRODUCTION PROTOCOL")
        );

        std::env::set_current_dir(original_dir).unwrap();
    }

    #[test]
    fn should_extract_all_embedded_assets_successfully() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path();

        let result = AssetExtractor::extract_all(path);
        assert!(result.is_ok());

        assert!(path.join("forge/assets/protocol.md").exists());
        assert!(path.join("forge/assets/agents/analyst.md").exists());
        assert!(path.join("forge/assets/schemas/manifest.json").exists());
    }
}

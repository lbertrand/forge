use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "../../forge/assets/"]
pub struct EmbeddedAssets;

pub struct AssetManager;

impl AssetManager {
    /// Gets the content of an embedded asset as a String if it exists.
    pub fn get_content(path: &str) -> Option<String> {
        EmbeddedAssets::get(path)
            .and_then(|file| std::str::from_utf8(&file.data).map(|s| s.to_string()).ok())
    }

    /// Gets the persona content from the embedded storage.
    pub fn get_persona(name: &str) -> Option<String> {
        let path = format!("agents/{}.md", name);
        Self::get_content(&path)
    }

    /// Gets the protocol markdown content.
    pub fn get_protocol() -> Option<String> {
        Self::get_content("protocol.md")
    }

    /// Gets the schema json content.
    pub fn get_schema(name: &str) -> Option<String> {
        let path = format!("schemas/{}.json", name);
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
}

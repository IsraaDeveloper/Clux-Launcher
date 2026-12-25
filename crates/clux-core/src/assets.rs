//! Asset index model and object URL helpers.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::error::{CluxError, Result};

/// Base URL for asset objects (shared by all versions).
pub const RESOURCES_URL: &str = "https://resources.download.minecraft.net";

/// `assets/indexes/<id>.json`.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AssetIndex {
    #[serde(default)]
    pub objects: HashMap<String, AssetObject>,
    #[serde(default, rename = "virtual")]
    pub is_virtual: bool,
    #[serde(default)]
    pub map_to_resources: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AssetObject {
    pub hash: String,
    #[serde(default)]
    pub size: u64,
}

impl AssetIndex {
    pub fn parse(raw: &str) -> Result<Self> {
        serde_json::from_str(raw).map_err(CluxError::from)
    }

    /// Assets whose hash is a valid 40-char hex SHA-1, sorted by hash so
    /// download order is deterministic.
    pub fn valid_objects(&self) -> Vec<&AssetObject> {
        let mut objects: Vec<&AssetObject> = self
            .objects
            .values()
            .filter(|object| is_valid_sha1(&object.hash))
            .collect();
        objects.sort_by(|a, b| a.hash.cmp(&b.hash));
        objects
    }
}

/// Two-character prefix folder for an asset hash.
pub fn object_prefix(hash: &str) -> &str {
    hash.get(..2).unwrap_or("00")
}

/// `https://resources.download.minecraft.net/<2>/<sha1>`.
pub fn object_url(hash: &str) -> String {
    format!("{}/{}/{}", RESOURCES_URL, object_prefix(hash), hash)
}

/// True for 40 lowercase hex characters (the form Mojang uses).
pub fn is_valid_sha1(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_index_and_builds_urls() {
        let hash_a = format!("ab{}", "0".repeat(37) + "1");
        let hash_b = format!("cd{}", "2".repeat(38));
        let raw = format!(
            r#"{{
                "objects": {{
                    "minecraft/sounds/click.ogg": {{"hash": "{hash_a}", "size": 12}},
                    "minecraft/lang/id_id.json": {{"hash": "{hash_b}", "size": 34}},
                    "broken/path": {{"hash": "../not-a-hash", "size": 1}}
                }}
            }}"#
        );
        let index = AssetIndex::parse(&raw).unwrap();
        assert_eq!(index.objects.len(), 3);
        let valid = index.valid_objects();
        assert_eq!(valid.len(), 2);
        assert!(valid[0].hash < valid[1].hash);
        assert_eq!(
            object_url(&hash_a),
            format!("https://resources.download.minecraft.net/ab/{hash_a}")
        );
        assert_eq!(object_prefix("abcdef"), "ab");
        assert!(is_valid_sha1("abcdef0123456789abcdef0123456789abcdef01"));
        assert!(!is_valid_sha1("ABCDEF0123456789abcdef0123456789abcdef01"));
        assert!(!is_valid_sha1("short"));
    }
}

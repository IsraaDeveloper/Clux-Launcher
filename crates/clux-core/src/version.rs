//! Deserialization model for Mojang's version JSON (version format 1).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// A version entry from `version_manifest_v2.json`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestVersion {
    pub id: String,
    #[serde(rename = "type")]
    pub version_type: String,
    pub url: String,
    #[serde(default)]
    pub time: Option<String>,
    #[serde(default)]
    pub release_time: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub compliance_level: Option<u32>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LatestVersions {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VersionManifest {
    pub latest: LatestVersions,
    pub versions: Vec<ManifestVersion>,
}

impl VersionManifest {
    pub fn find(&self, version_id: &str) -> Option<&ManifestVersion> {
        self.versions.iter().find(|entry| entry.id == version_id)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionJson {
    pub id: String,
    #[serde(rename = "type")]
    pub version_type: String,
    pub main_class: String,
    /// Asset index id used by pre-1.7 versions (and duplicated by `assetIndex`).
    #[serde(default)]
    pub assets: Option<String>,
    #[serde(default)]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default)]
    pub downloads: Option<VersionDownloads>,
    #[serde(default)]
    pub java_version: Option<JavaVersion>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default)]
    pub arguments: Option<Arguments>,
    /// Pre-1.13 versions put the game arguments in one string.
    #[serde(default)]
    pub minecraft_arguments: Option<String>,
    #[serde(default)]
    pub logging: Option<Logging>,
    #[serde(default)]
    pub release_time: Option<String>,
    #[serde(default)]
    pub time: Option<String>,
}

impl VersionJson {
    /// Java major bundled with Clux that should run this version.
    pub fn java_major(&self) -> u32 {
        if let Some(required) = self
            .java_version
            .as_ref()
            .and_then(|java| java.major_version)
        {
            return map_java_major(required);
        }
        fallback_java_major(&self.id)
    }

    pub fn asset_index_id(&self) -> Option<String> {
        self.asset_index
            .as_ref()
            .map(|index| index.id.clone())
            .or_else(|| self.assets.clone())
    }
}

/// Maps the minimum Java version declared by Mojang to one of our four
/// bundled runtimes (8, 17, 21, 25). Newer requirements cap at Java 25 for now.
pub fn map_java_major(required: u32) -> u32 {
    match required {
        0..=8 => 8,
        9..=17 => 17,
        18..=21 => 21,
        _ => 25,
    }
}

/// Fallback mapping from a version id such as `1.20.4` or `26.4.1` when the
/// version JSON has no `javaVersion` block.
pub fn fallback_java_major(version_id: &str) -> u32 {
    let trimmed = version_id.trim();
    let mut parts = trimmed.split(['.', '-', ' ']);
    let leading = |part: &str| -> Option<u32> {
        let digits: String = part.chars().take_while(|ch| ch.is_ascii_digit()).collect();
        digits.parse::<u32>().ok()
    };
    let first = parts.next().and_then(leading);
    let second = parts.next().and_then(leading);
    let third = parts.next().and_then(leading);

    if let (Some(1), Some(minor)) = (first, second) {
        let patch = third.unwrap_or(0);
        return match minor {
            0..=16 => 8,
            17..=19 => 17,
            20 if patch <= 4 => 17,
            20 | 21 => 21,
            _ => 25,
        };
    }
    if let Some(major) = first {
        if major >= 26 {
            return 25;
        }
        if major >= 22 {
            return 21;
        }
    }
    // Snapshots such as `24w14a` or `25w01a` encode the year first.
    if trimmed.len() >= 2 {
        let year: String = trimmed
            .chars()
            .take_while(|ch| ch.is_ascii_digit())
            .collect();
        if let Ok(year) = year.parse::<u32>() {
            if (22..=25).contains(&year) {
                return 21;
            }
            if year >= 26 {
                return 25;
            }
        }
    }
    8
}

/// True for versions that accept `--graphicsBackend opengl|vulkan|default`.
/// Mojang added the flag with the SDL3 renderer in the 26.2 line.
pub fn supports_graphics_backend(version_id: &str) -> bool {
    let head: String = version_id
        .chars()
        .take_while(|ch| ch.is_ascii_digit() || *ch == '.')
        .collect();
    let numbers: Vec<u32> = head
        .split('.')
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse::<u32>().ok())
        .collect();
    match numbers.as_slice() {
        [major, minor, ..] => *major > 26 || (*major == 26 && *minor >= 2),
        _ => false,
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    #[serde(default)]
    pub component: Option<String>,
    #[serde(default)]
    pub major_version: Option<u32>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionDownloads {
    #[serde(default)]
    pub client: Option<Artifact>,
    #[serde(default)]
    pub server: Option<Artifact>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndexRef {
    pub id: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub total_size: Option<u64>,
    #[serde(default)]
    pub url: String,
}

/// A downloadable file. `path` is relative to the folder named by context
/// (libraries dir, assets dir, ...) and may be absent on logging artifacts.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Artifact {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub url: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LibraryDownloads {
    #[serde(default)]
    pub artifact: Option<Artifact>,
    #[serde(default)]
    pub classifiers: Option<HashMap<String, Artifact>>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    pub name: String,
    #[serde(default)]
    pub downloads: Option<LibraryDownloads>,
    /// Legacy mapping, e.g. `{"windows": "natives-windows-${arch}"}`.
    #[serde(default)]
    pub natives: Option<HashMap<String, String>>,
    #[serde(default)]
    pub extract: Option<Extract>,
    #[serde(default)]
    pub rules: Option<Vec<Rule>>,
    /// Legacy Maven repository root used when `downloads` is absent.
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Argument>,
    #[serde(default)]
    pub jvm: Vec<Argument>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Argument {
    Plain(String),
    Conditional {
        rules: Vec<Rule>,
        value: ArgumentValue,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum ArgumentValue {
    One(String),
    Many(Vec<String>),
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Rule {
    pub action: RuleAction,
    #[serde(default)]
    pub os: Option<OsRule>,
    #[serde(default)]
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RuleAction {
    Allow,
    Deny,
    /// Legacy manifests (pre-1.13) use `"disallow"` as the opposite of `allow`.
    Disallow,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct OsRule {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub arch: Option<String>,
    /// Regular expression matched against the OS version string.
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct Logging {
    #[serde(default)]
    pub client: Option<LoggingClient>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoggingClient {
    /// e.g. `-Dlog4j.configurationFile=${path}`.
    pub argument: String,
    pub file: Artifact,
    #[serde(rename = "type", default)]
    pub log_type: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_mapping_matches_runtime_table() {
        assert_eq!(map_java_major(8), 8);
        assert_eq!(map_java_major(16), 17);
        assert_eq!(map_java_major(17), 17);
        assert_eq!(map_java_major(21), 21);
        assert_eq!(map_java_major(25), 25);
        assert_eq!(map_java_major(30), 25);
    }

    #[test]
    fn fallback_mapping_uses_version_id() {
        assert_eq!(fallback_java_major("1.16.5"), 8);
        assert_eq!(fallback_java_major("1.20.4"), 17);
        assert_eq!(fallback_java_major("1.20.5"), 21);
        assert_eq!(fallback_java_major("1.20.5-pre1"), 21);
        assert_eq!(fallback_java_major("1.20.4-pre1"), 17);
        assert_eq!(fallback_java_major("1.21.11"), 21);
        assert_eq!(fallback_java_major("26.1.2"), 25);
        assert_eq!(fallback_java_major("26.4.1"), 25);
    }

    #[test]
    fn graphics_backend_starts_at_26_2() {
        for id in ["26.2", "26.2.1", "26.4", "26.4.1", "26.4.1-rc-4", "27.1"] {
            assert!(supports_graphics_backend(id), "{id}");
        }
        for id in ["26.1", "26.1.2", "26.1-snapshot-5", "1.21.11", "25w46a"] {
            assert!(!supports_graphics_backend(id), "{id}");
        }
    }
}

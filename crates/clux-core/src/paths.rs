use std::path::{Path, PathBuf};

/// Layout of the launcher's data directory.
///
/// ```text
/// <root>/
/// ├─ config.json
/// ├─ meta/version_manifest_v2.json
/// ├─ versions/<id>/<id>.json | <id>.jar
/// ├─ libraries/<maven-path>
/// ├─ assets/indexes/<id>.json
/// ├─ assets/objects/<2-digit>/<sha1>
/// ├─ assets/logging/<log-config-id>
/// ├─ natives/<hash>/
/// ├─ instances/<instance-id>/instance.json | game/ | logs/
/// └─ logs/
/// ```
#[derive(Debug, Clone)]
pub struct DataPaths {
    root: PathBuf,
}

impl DataPaths {
    /// Creates a layout rooted at `root`. Relative paths are made absolute so
    /// arguments handed to Java are always unambiguous.
    pub fn new(root: impl AsRef<Path>) -> Self {
        let root = root.as_ref();
        let absolute = if root.is_absolute() {
            root.to_path_buf()
        } else {
            std::env::current_dir()
                .map(|cwd| cwd.join(root))
                .unwrap_or_else(|_| root.to_path_buf())
        };
        Self { root: absolute }
    }

    /// Default data root: `CLUX_DATA_DIR`, else `%APPDATA%\CluxLauncher`,
    /// else `~/.cluxlauncher`.
    pub fn from_env() -> Self {
        if let Some(dir) = std::env::var_os("CLUX_DATA_DIR") {
            if !dir.is_empty() {
                return Self::new(PathBuf::from(dir));
            }
        }
        #[cfg(windows)]
        if let Some(appdata) = std::env::var_os("APPDATA") {
            if !appdata.is_empty() {
                return Self::new(PathBuf::from(appdata).join("CluxLauncher"));
            }
        }
        if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
            return Self::new(PathBuf::from(home).join(".cluxlauncher"));
        }
        Self::new("CluxLauncher")
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn config_file(&self) -> PathBuf {
        self.root.join("config.json")
    }

    pub fn meta_dir(&self) -> PathBuf {
        self.root.join("meta")
    }

    pub fn manifest_cache(&self) -> PathBuf {
        self.meta_dir().join("version_manifest_v2.json")
    }

    pub fn versions_dir(&self) -> PathBuf {
        self.root.join("versions")
    }

    pub fn version_dir(&self, version_id: &str) -> PathBuf {
        self.versions_dir().join(version_id)
    }

    pub fn version_json(&self, version_id: &str) -> PathBuf {
        self.version_dir(version_id).join(format!("{version_id}.json"))
    }

    pub fn version_jar(&self, version_id: &str) -> PathBuf {
        self.version_dir(version_id).join(format!("{version_id}.jar"))
    }

    pub fn libraries_dir(&self) -> PathBuf {
        self.root.join("libraries")
    }

    /// `relative` is a Maven-style path such as `org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar`.
    pub fn library_file(&self, relative: &str) -> PathBuf {
        let mut path = self.libraries_dir();
        for part in relative.split(['/', '\\']).filter(|part| !part.is_empty()) {
            path.push(part);
        }
        path
    }

    pub fn assets_dir(&self) -> PathBuf {
        self.root.join("assets")
    }

    pub fn asset_indexes_dir(&self) -> PathBuf {
        self.assets_dir().join("indexes")
    }

    pub fn asset_index_file(&self, index_id: &str) -> PathBuf {
        self.asset_indexes_dir().join(format!("{index_id}.json"))
    }

    pub fn asset_objects_dir(&self) -> PathBuf {
        self.assets_dir().join("objects")
    }

    pub fn asset_object_file(&self, hash: &str) -> PathBuf {
        let prefix = hash.get(..2).unwrap_or("00");
        self.asset_objects_dir().join(prefix).join(hash)
    }

    pub fn logging_dir(&self) -> PathBuf {
        self.assets_dir().join("logging")
    }

    pub fn logging_file(&self, id: &str) -> PathBuf {
        self.logging_dir().join(id)
    }

    pub fn natives_dir(&self, hash: &str) -> PathBuf {
        self.root.join("natives").join(hash)
    }

    pub fn instances_dir(&self) -> PathBuf {
        self.root.join("instances")
    }

    pub fn instance_dir(&self, instance_id: &str) -> PathBuf {
        self.instances_dir().join(instance_id)
    }

    pub fn instance_file(&self, instance_id: &str) -> PathBuf {
        self.instance_dir(instance_id).join("instance.json")
    }

    pub fn game_dir(&self, instance_id: &str) -> PathBuf {
        self.instance_dir(instance_id).join("game")
    }

    pub fn instance_logs_dir(&self, instance_id: &str) -> PathBuf {
        self.instance_dir(instance_id).join("logs")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }
}

/// Keeps a user-supplied identifier safe to use as a single folder name.
pub fn sanitize_id(input: &str) -> String {
    let cleaned: String = input
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-') {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('.');
    if trimmed.is_empty() {
        "instance".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_is_consistent() {
        let paths = DataPaths::new(r"D:\Data\Clux");
        assert_eq!(paths.version_json("1.21.11"), PathBuf::from(r"D:\Data\Clux\versions\1.21.11\1.21.11.json"));
        assert_eq!(paths.version_jar("1.21.11"), PathBuf::from(r"D:\Data\Clux\versions\1.21.11\1.21.11.jar"));
        assert_eq!(
            paths.library_file("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar"),
            PathBuf::from(r"D:\Data\Clux\libraries\org\lwjgl\lwjgl\3.3.3\lwjgl-3.3.3.jar")
        );
        assert_eq!(paths.asset_index_file("29"), PathBuf::from(r"D:\Data\Clux\assets\indexes\29.json"));
        assert_eq!(
            paths.asset_object_file("abcdef0123456789"),
            PathBuf::from(r"D:\Data\Clux\assets\objects\ab\abcdef0123456789")
        );
        assert_eq!(paths.game_dir("1.21.11"), PathBuf::from(r"D:\Data\Clux\instances\1.21.11\game"));
    }

    #[test]
    fn sanitize_keeps_safe_ids() {
        assert_eq!(sanitize_id("1.21.11"), "1.21.11");
        assert_eq!(sanitize_id("my instance/1"), "my_instance_1");
        assert_eq!(sanitize_id("..."), "instance");
    }
}

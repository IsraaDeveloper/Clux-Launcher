//! Small JSON stores for launcher settings and instances.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::args::{DEFAULT_MEMORY_MAX_MB, DEFAULT_MEMORY_MIN_MB};
use crate::error::{IoResultExt, Result};
use crate::paths::{DataPaths, sanitize_id};

/// Seconds since the Unix epoch.
pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// Optional window size passed to Minecraft for one launch.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
}

impl Resolution {
    /// Clamps the size to a sane range; zero or absurd values become `None`.
    pub fn normalized(self) -> Option<Self> {
        if self.width == 0 || self.height == 0 {
            return None;
        }
        Some(Self {
            width: self.width.clamp(320, 7680),
            height: self.height.clamp(240, 4320),
        })
    }
}

/// `<root>/config.json` — launcher-wide settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LauncherConfig {
    pub memory_min_mb: u32,
    pub memory_max_mb: u32,
    /// Default custom window size; `None` leaves Minecraft's own default.
    pub resolution: Option<Resolution>,
    /// Last successfully launched version id.
    pub last_version: Option<String>,
    /// Last username used (informational).
    pub last_username: Option<String>,
    /// Optional override for the bundled Java major; `None` follows the
    /// version JSON's requirement.
    pub java_major_override: Option<u32>,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            memory_min_mb: DEFAULT_MEMORY_MIN_MB,
            memory_max_mb: DEFAULT_MEMORY_MAX_MB,
            resolution: None,
            last_version: None,
            last_username: None,
            java_major_override: None,
        }
    }
}

/// Loads `config.json`, falling back to defaults when missing or unreadable.
pub fn load_config(paths: &DataPaths) -> LauncherConfig {
    let path = paths.config_file();
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<LauncherConfig>(&raw).ok())
        .map(LauncherConfig::normalize)
        .unwrap_or_default()
}

impl LauncherConfig {
    /// Clamps nonsensical values (e.g. max < min) so launching never breaks.
    pub fn normalize(mut self) -> Self {
        if self.memory_min_mb == 0 {
            self.memory_min_mb = DEFAULT_MEMORY_MIN_MB;
        }
        if self.memory_max_mb == 0 {
            self.memory_max_mb = DEFAULT_MEMORY_MAX_MB;
        }
        self.memory_min_mb = self.memory_min_mb.clamp(128, 65_536);
        self.memory_max_mb = self.memory_max_mb.clamp(128, 65_536);
        if self.memory_max_mb < self.memory_min_mb {
            self.memory_max_mb = self.memory_min_mb;
        }
        self.resolution = self.resolution.and_then(Resolution::normalized);
        self
    }
}

/// Writes `config.json` atomically (write to `.tmp`, then rename).
pub fn save_config(paths: &DataPaths, config: &LauncherConfig) -> Result<()> {
    write_json(&paths.config_file(), config)
}

/// Graphics backend accepted by 26.2+ versions through `--graphicsBackend`.
pub const GRAPHICS_BACKENDS: [&str; 3] = ["default", "opengl", "vulkan"];

/// True for the backend value the version accepts on its command line.
pub fn is_valid_graphics_backend(value: &str) -> bool {
    GRAPHICS_BACKENDS.contains(&value)
}

/// `<root>/instances/<id>/instance.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceConfig {
    pub id: String,
    pub version_id: String,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub last_played: Option<u64>,
    /// Per-instance memory override; `None` follows the launcher default.
    #[serde(default)]
    pub memory_min_mb: Option<u32>,
    #[serde(default)]
    pub memory_max_mb: Option<u32>,
    /// Per-instance window size; `None` follows the launcher default.
    #[serde(default)]
    pub resolution: Option<Resolution>,
    /// `default` / `opengl` / `vulkan` for 26.2+; `None` uses the version default.
    #[serde(default)]
    pub graphics_backend: Option<String>,
    /// Extra JVM flags split on whitespace (quotes supported).
    #[serde(default)]
    pub extra_jvm_args: Vec<String>,
}

impl InstanceConfig {
    /// Clamps instance overrides to sane values and drops unknown backends.
    pub fn normalize(mut self) -> Self {
        if let Some(min) = self.memory_min_mb {
            self.memory_min_mb = Some(min.clamp(128, 65_536));
        }
        if let Some(max) = self.memory_max_mb {
            self.memory_max_mb = Some(max.clamp(128, 65_536));
        }
        if let (Some(min), Some(max)) = (self.memory_min_mb, self.memory_max_mb) {
            if max < min {
                self.memory_max_mb = Some(min);
            }
        }
        self.resolution = self.resolution.and_then(Resolution::normalized);
        self.graphics_backend = self
            .graphics_backend
            .map(|value| value.trim().to_ascii_lowercase())
            .filter(|value| is_valid_graphics_backend(value))
            .filter(|value| value != "default");
        self
    }
}

/// Splits a whitespace-separated argument line, keeping quoted groups intact.
/// An unterminated quote takes the rest of the line.
pub fn split_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut touched = false;
    for ch in input.chars() {
        if let Some(active) = quote {
            if ch == active {
                quote = None;
            } else {
                current.push(ch);
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            touched = true;
        } else if ch.is_whitespace() {
            if touched || !current.is_empty() {
                args.push(std::mem::take(&mut current));
                touched = false;
            }
        } else {
            current.push(ch);
        }
    }
    if touched || !current.is_empty() {
        args.push(current);
    }
    args
}

/// Loads an instance file. The version id is checked against `expected`
/// because the instance id normally equals the version id.
pub fn load_instance(paths: &DataPaths, instance_id: &str) -> Option<InstanceConfig> {
    let path = paths.instance_file(&sanitize_id(instance_id));
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<InstanceConfig>(&raw)
        .ok()
        .map(InstanceConfig::normalize)
}

/// Creates the instance config if missing, or returns the existing one.
pub fn ensure_instance(
    paths: &DataPaths,
    instance_id: &str,
    version_id: &str,
) -> Result<InstanceConfig> {
    let id = sanitize_id(instance_id);
    if let Some(existing) = load_instance(paths, &id) {
        if existing.version_id == version_id {
            return Ok(existing.normalize());
        }
    }
    let config = InstanceConfig {
        id: id.clone(),
        version_id: version_id.to_string(),
        created_at: now_unix(),
        last_played: None,
        memory_min_mb: None,
        memory_max_mb: None,
        resolution: None,
        graphics_backend: None,
        extra_jvm_args: Vec::new(),
    };
    save_instance(paths, &config)?;
    std::fs::create_dir_all(paths.game_dir(&id)).at(paths.game_dir(&id))?;
    std::fs::create_dir_all(paths.instance_logs_dir(&id)).at(paths.instance_logs_dir(&id))?;
    Ok(config)
}

/// Writes `instance.json`, creating the instance directories.
pub fn save_instance(paths: &DataPaths, instance: &InstanceConfig) -> Result<()> {
    let id = sanitize_id(&instance.id);
    let dir = paths.instance_dir(&id);
    std::fs::create_dir_all(&dir).at(&dir)?;
    write_json(&paths.instance_file(&id), instance)
}

/// Marks an instance as launched now.
pub fn mark_played(paths: &DataPaths, instance: &mut InstanceConfig) -> Result<()> {
    instance.last_played = Some(now_unix());
    save_instance(paths, instance)
}

/// Deletes an instance folder (config, game directory and logs). Returns
/// `false` when no such instance folder exists. Callers should make sure the
/// game is not running.
pub fn delete_instance(paths: &DataPaths, instance_id: &str) -> Result<bool> {
    let id = sanitize_id(instance_id);
    let dir = paths.instance_dir(&id);
    if !dir.is_dir() {
        return Ok(false);
    }
    std::fs::remove_dir_all(&dir).at(&dir)?;
    Ok(true)
}

/// All valid instance files under `instances/`.
pub fn list_instances(paths: &DataPaths) -> Vec<InstanceConfig> {
    let mut instances: Vec<InstanceConfig> = Vec::new();
    let Ok(entries) = std::fs::read_dir(paths.instances_dir()) else {
        return instances;
    };
    for entry in entries.flatten() {
        let path = entry.path().join("instance.json");
        if let Ok(raw) = std::fs::read_to_string(path) {
            if let Ok(config) = serde_json::from_str::<InstanceConfig>(&raw) {
                instances.push(config.normalize());
            }
        }
    }
    instances.sort_by(|a, b| b.last_played.cmp(&a.last_played).then(a.id.cmp(&b.id)));
    instances
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).at(parent)?;
    }
    let body = serde_json::to_string_pretty(value)?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, body.as_bytes()).at(&tmp)?;
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    std::fs::rename(&tmp, path).at(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_paths(tag: &str) -> DataPaths {
        let dir = std::env::temp_dir().join(format!("clux-store-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        DataPaths::new(dir)
    }

    #[test]
    fn config_round_trips_and_normalizes() {
        let paths = temp_paths("config");
        let defaults = load_config(&paths);
        assert_eq!(defaults.memory_max_mb, DEFAULT_MEMORY_MAX_MB);

        let mut config = defaults.clone();
        config.memory_min_mb = 1024;
        config.memory_max_mb = 4096;
        config.last_version = Some("1.21.11".into());
        config.last_username = Some("Israa".into());
        save_config(&paths, &config).unwrap();

        let loaded = load_config(&paths);
        assert_eq!(loaded.memory_min_mb, 1024);
        assert_eq!(loaded.memory_max_mb, 4096);
        assert_eq!(loaded.last_version.as_deref(), Some("1.21.11"));

        let broken = LauncherConfig {
            memory_min_mb: 2048,
            memory_max_mb: 512,
            ..Default::default()
        }
        .normalize();
        assert_eq!(broken.memory_max_mb, 2048);

        let _ = std::fs::remove_dir_all(paths.root());
    }

    #[test]
    fn instance_lifecycle() {
        let paths = temp_paths("instances");
        let instance = ensure_instance(&paths, "1.21.11", "1.21.11").unwrap();
        assert_eq!(instance.version_id, "1.21.11");
        assert!(instance.last_played.is_none());
        assert!(paths.game_dir("1.21.11").is_dir());

        let again = ensure_instance(&paths, "1.21.11", "1.21.11").unwrap();
        assert_eq!(again.created_at, instance.created_at);

        let mut played = instance.clone();
        mark_played(&paths, &mut played).unwrap();
        let all = list_instances(&paths);
        assert_eq!(all.len(), 1);
        assert!(all[0].last_played.is_some());

        let other = ensure_instance(&paths, "my instance/1", "1.20.4").unwrap();
        assert_eq!(other.id, "my_instance_1");
        assert_eq!(
            load_instance(&paths, "my_instance_1").unwrap().version_id,
            "1.20.4"
        );
        assert_eq!(list_instances(&paths).len(), 2);

        assert!(delete_instance(&paths, "my_instance_1").unwrap());
        assert!(!delete_instance(&paths, "my_instance_1").unwrap());
        assert_eq!(list_instances(&paths).len(), 1);

        let _ = std::fs::remove_dir_all(paths.root());
    }

    #[test]
    fn resolution_is_normalized_and_clamped() {
        assert_eq!(
            Resolution {
                width: 0,
                height: 720
            }
            .normalized(),
            None
        );
        assert_eq!(
            Resolution {
                width: 100,
                height: 100
            }
            .normalized(),
            Some(Resolution {
                width: 320,
                height: 240
            })
        );
        assert_eq!(
            Resolution {
                width: 1920,
                height: 1080
            }
            .normalized(),
            Some(Resolution {
                width: 1920,
                height: 1080
            })
        );
        let config = LauncherConfig {
            resolution: Some(Resolution {
                width: 1280,
                height: 720,
            }),
            ..Default::default()
        };
        assert_eq!(
            config.normalize().resolution,
            Some(Resolution {
                width: 1280,
                height: 720
            })
        );
    }

    #[test]
    fn instance_overrides_normalize_and_split_args() {
        let instance = ensure_instance(&temp_paths("overrides"), "1.21.11", "1.21.11").unwrap();
        let mut updated = instance.clone();
        updated.memory_min_mb = Some(50);
        updated.memory_max_mb = Some(64);
        updated.resolution = Some(Resolution {
            width: 0,
            height: 720,
        });
        updated.graphics_backend = Some(" OPENGL ".into());
        updated.extra_jvm_args = split_args("-XX:+UseG1GC -Dfoo=\"bar baz\" 'x y'  -Dz=1");
        let saved = updated.normalize();
        assert_eq!(saved.memory_min_mb, Some(128));
        assert_eq!(saved.memory_max_mb, Some(128));
        assert_eq!(saved.resolution, None);
        assert_eq!(saved.graphics_backend.as_deref(), Some("opengl"));
        assert_eq!(
            saved.extra_jvm_args,
            vec!["-XX:+UseG1GC", "-Dfoo=bar baz", "x y", "-Dz=1"]
        );

        let mut invalid = instance.clone();
        invalid.graphics_backend = Some("metal".into());
        assert_eq!(invalid.normalize().graphics_backend, None);

        let mut defaulted = instance;
        defaulted.graphics_backend = Some("default".into());
        assert_eq!(defaulted.normalize().graphics_backend, None);

        let _ = std::fs::remove_dir_all(
            std::env::temp_dir().join(format!("clux-store-overrides-{}", std::process::id())),
        );
    }
}

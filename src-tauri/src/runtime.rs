//! Built-in Java runtime discovery.
//!
//! Runtimes are bundled with the application under `resources/runtimes/<major>/`
//! (Temurin JRE, fetched by `scripts/setup-runtimes.ps1`). This module only
//! reports what is present; it never downloads or modifies runtimes.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

/// Java majors shipped with Clux Launcher.
pub const SUPPORTED_MAJORS: [u32; 4] = [8, 17, 21, 25];

const DATA_DIR_NAME: &str = "CluxLauncher";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeInfo {
    pub major: u32,
    pub label: String,
    pub available: bool,
    pub java_version: Option<String>,
    pub release: Option<String>,
    pub vendor: Option<String>,
    pub java_exe: Option<String>,
    pub dir: Option<String>,
    pub license: Option<String>,
    pub source_url: Option<String>,
    pub sha256: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub identifier: String,
    pub data_dir: String,
    pub runtimes_dir: Option<String>,
    pub runtimes_bundled: bool,
}

/// Metadata written by `scripts/setup-runtimes.ps1` next to each runtime.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct RuntimeMeta {
    #[serde(default)]
    vendor: Option<String>,
    #[serde(default)]
    release: Option<String>,
    #[serde(default)]
    license: Option<String>,
    #[serde(default)]
    source_url: Option<String>,
    #[serde(default)]
    sha256: Option<String>,
}

struct RuntimeRoot {
    path: PathBuf,
    bundled: bool,
}

/// Locate the directory that holds `<major>/bin/java.exe`.
///
/// Checked in order:
/// 1. `CLUX_RUNTIMES_DIR` environment override (useful for tests/CI).
/// 2. Bundled resources in release builds: `resources/runtimes/` and `runtimes/`
///    inside Tauri's resource directory.
/// 3. `src-tauri/resources/runtimes` next to the crate. In debug builds this is
///    tried before the resource directory; in release builds it is only a last
///    resort so a locally installed checkout never masks the bundled runtimes.
/// Where an override via CLI/env points, else `%APPDATA%\CluxLauncher`.
pub(crate) fn resolve_data_dir(app: &AppHandle) -> PathBuf {
    if let Some(overridden) = env::var_os("CLUX_DATA_DIR") {
        if !overridden.is_empty() {
            return PathBuf::from(overridden);
        }
    }
    app.path()
        .data_dir()
        .map(|dir| dir.join(DATA_DIR_NAME))
        .unwrap_or_else(|_| PathBuf::from(DATA_DIR_NAME))
}

/// Path to the runtime root (the folder that contains `8/`, `17/`, ...).
pub(crate) fn runtime_root_path(app: &AppHandle) -> Option<PathBuf> {
    find_runtime_root(app).map(|root| root.path)
}

fn find_runtime_root(app: &AppHandle) -> Option<RuntimeRoot> {
    let mut candidates: Vec<(PathBuf, bool)> = Vec::new();

    if let Ok(overridden) = env::var("CLUX_RUNTIMES_DIR") {
        if !overridden.trim().is_empty() {
            candidates.push((PathBuf::from(overridden), false));
        }
    }

    let dev_dir = || {
        (
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("resources")
                .join("runtimes"),
            false,
        )
    };

    #[cfg(debug_assertions)]
    candidates.push(dev_dir());

    if let Ok(resource_dir) = app.path().resource_dir() {
        candidates.push((resource_dir.join("resources").join("runtimes"), true));
        candidates.push((resource_dir.join("runtimes"), true));
    }

    #[cfg(not(debug_assertions))]
    candidates.push(dev_dir());

    let existing: Vec<(PathBuf, bool)> = candidates
        .into_iter()
        .filter(|(path, _)| path.is_dir())
        .collect();

    existing
        .iter()
        .find(|(path, _)| has_any_runtime(path))
        .or_else(|| existing.first())
        .cloned()
        .map(|(path, bundled)| RuntimeRoot {
            path: simplify_path(path),
            bundled,
        })
}

/// Tauri's `resource_dir()` on Windows is a verbatim path (`\\?\D:\...`).
/// Strip that prefix for ordinary drive paths so the UI shows and stores a
/// familiar path. Non-disk paths (e.g. verbatim UNC shares) are left untouched.
fn simplify_path(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        let bytes = rest.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return PathBuf::from(rest);
        }
    }
    path
}

fn has_any_runtime(root: &Path) -> bool {
    SUPPORTED_MAJORS
        .iter()
        .any(|major| root.join(major.to_string()).is_dir())
}

fn read_meta(major_dir: &Path) -> Option<RuntimeMeta> {
    let raw = fs::read_to_string(major_dir.join("runtime.json")).ok()?;
    serde_json::from_str::<RuntimeMeta>(&raw).ok()
}

/// Extract `JAVA_VERSION` from the Temurin `release` file, e.g. `"21.0.13.1"`.
fn read_java_version(major_dir: &Path) -> Option<String> {
    let raw = fs::read_to_string(major_dir.join("release")).ok()?;
    raw.lines()
        .find_map(|line| line.strip_prefix("JAVA_VERSION="))
        .map(|value| value.trim().trim_matches('"').to_string())
        .filter(|value| !value.is_empty())
}

fn probe_runtime(major: u32, root: Option<&RuntimeRoot>) -> RuntimeInfo {
    let label = format!("Java {major}");
    let empty = |reason: &str| RuntimeInfo {
        major,
        label: label.clone(),
        available: false,
        java_version: None,
        release: None,
        vendor: None,
        java_exe: None,
        dir: None,
        license: None,
        source_url: None,
        sha256: None,
        reason: Some(reason.to_string()),
    };

    let Some(root) = root else {
        return empty("Folder runtime belum tersedia. Jalankan scripts/setup-runtimes.ps1.");
    };

    let major_dir = root.path.join(major.to_string());
    let java_exe = major_dir.join("bin").join("java.exe");
    if !java_exe.is_file() {
        return empty(&format!(
            "Runtime Java {major} belum dipasang. Jalankan scripts/setup-runtimes.ps1."
        ));
    }

    let meta = read_meta(&major_dir).unwrap_or_default();
    RuntimeInfo {
        major,
        label,
        available: true,
        java_version: read_java_version(&major_dir),
        release: meta.release,
        vendor: Some(meta.vendor.unwrap_or_else(|| "Eclipse Temurin".to_string())),
        java_exe: Some(java_exe.to_string_lossy().into_owned()),
        dir: Some(major_dir.to_string_lossy().into_owned()),
        license: Some(
            meta.license
                .unwrap_or_else(|| "GPLv2 with Classpath Exception".to_string()),
        ),
        source_url: meta.source_url,
        sha256: meta.sha256,
        reason: None,
    }
}

pub fn collect_runtime_status(app: &AppHandle) -> Vec<RuntimeInfo> {
    let root = find_runtime_root(app);
    SUPPORTED_MAJORS
        .iter()
        .map(|major| probe_runtime(*major, root.as_ref()))
        .collect()
}

pub fn app_info(app: &AppHandle) -> AppInfo {
    let data_dir = resolve_data_dir(app);

    let root = find_runtime_root(app);

    AppInfo {
        name: "Clux Launcher".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        identifier: "com.israadev.cluxlauncher".to_string(),
        data_dir: data_dir.to_string_lossy().into_owned(),
        runtimes_dir: root
            .as_ref()
            .map(|entry| entry.path.to_string_lossy().into_owned()),
        runtimes_bundled: root.map(|entry| entry.bundled).unwrap_or(false),
    }
}

#[cfg(test)]
mod tests {
    use super::simplify_path;
    use std::path::PathBuf;

    #[test]
    fn strips_verbatim_prefix_from_drive_paths() {
        assert_eq!(
            simplify_path(PathBuf::from(r"\\?\D:\Clux\resources\runtimes")),
            PathBuf::from(r"D:\Clux\resources\runtimes")
        );
    }

    #[test]
    fn keeps_regular_paths_unchanged() {
        assert_eq!(
            simplify_path(PathBuf::from(r"D:\Clux\resources\runtimes")),
            PathBuf::from(r"D:\Clux\resources\runtimes")
        );
        assert_eq!(
            simplify_path(PathBuf::from(r"\\server\share\runtimes")),
            PathBuf::from(r"\\server\share\runtimes")
        );
    }
}

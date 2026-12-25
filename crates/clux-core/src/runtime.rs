//! Locating the bundled Java runtimes (Temurin 8, 17, 21, 25).
//!
//! The launcher ships runtimes under `runtimes/<major>/bin/java.exe` next to
//! the executable (Tauri resources) or in `src-tauri/resources/runtimes` while
//! developing. `CLUX_RUNTIMES_DIR` or an explicit path overrides discovery.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::error::{CluxError, Result};

/// Java majors bundled with Clux Launcher.
pub const SUPPORTED_MAJORS: [u32; 4] = [8, 17, 21, 25];

/// A usable runtime on disk.
#[derive(Debug, Clone)]
pub struct RuntimeInstall {
    pub major: u32,
    pub dir: PathBuf,
    pub java_exe: PathBuf,
    pub java_version: Option<String>,
}

/// Candidate roots checked in order. Only existing directories are returned.
pub fn candidate_runtime_roots(explicit: Option<&Path>) -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Some(dir) = explicit {
        candidates.push(dir.to_path_buf());
    }
    if let Ok(dir) = std::env::var("CLUX_RUNTIMES_DIR") {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            candidates.push(PathBuf::from(trimmed));
        }
    }

    // 1. Next to the running executable: the layout used by release builds
    //    (`<exe dir>/resources/runtimes` or `<exe dir>/runtimes`).
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            candidates.push(exe_dir.join("resources").join("runtimes"));
            candidates.push(exe_dir.join("runtimes"));
            // 2. Walk up towards the repository root: works for
            //    `target/debug/clux.exe` and `crates/target/debug/clux.exe`.
            for ancestor in exe_dir.ancestors().skip(1).take(5) {
                candidates.push(ancestor.join("src-tauri").join("resources").join("runtimes"));
                candidates.push(ancestor.join("resources").join("runtimes"));
            }
        }
    }

    // 3. Compile-time locations (repository checkout).
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    if let Some(repo_root) = manifest_dir.parent().and_then(Path::parent) {
        candidates.push(repo_root.join("src-tauri").join("resources").join("runtimes"));
    }
    candidates.push(manifest_dir.join("resources").join("runtimes"));

    // 4. Working directory fallback.
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("src-tauri").join("resources").join("runtimes"));
        candidates.push(cwd.join("resources").join("runtimes"));
    }

    let mut seen = HashSet::new();
    candidates
        .into_iter()
        .filter(|path| path.is_dir())
        .filter(|path| seen.insert(path.clone()))
        .collect()
}

/// Name of the Java launcher for this platform.
pub fn java_binary_name() -> &'static str {
    if cfg!(windows) { "java.exe" } else { "java" }
}

fn runtime_in(root: &Path, major: u32) -> Option<RuntimeInstall> {
    let dir = root.join(major.to_string());
    let java_exe = dir.join("bin").join(java_binary_name());
    if !java_exe.is_file() {
        return None;
    }
    let java_version = std::fs::read_to_string(dir.join("release"))
        .ok()
        .and_then(|raw| {
            raw.lines()
                .find_map(|line| line.strip_prefix("JAVA_VERSION="))
                .map(|value| value.trim().trim_matches('"').to_string())
        })
        .filter(|value| !value.is_empty());
    Some(RuntimeInstall {
        major,
        dir,
        java_exe,
        java_version,
    })
}

/// Locates the bundled runtime for `major`.
pub fn locate_runtime(major: u32, explicit_root: Option<&Path>) -> Result<RuntimeInstall> {
    let roots = candidate_runtime_roots(explicit_root);
    for root in &roots {
        if let Some(found) = runtime_in(root, major) {
            return Ok(found);
        }
    }
    let searched = if roots.is_empty() {
        "(tidak ada folder runtime yang ditemukan)".to_string()
    } else {
        roots
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join("; ")
    };
    Err(CluxError::RuntimeNotFound { major, searched })
}

/// Path to `java.exe` for `major`.
pub fn java_exe(major: u32, explicit_root: Option<&Path>) -> Result<PathBuf> {
    Ok(locate_runtime(major, explicit_root)?.java_exe)
}

/// Lists all supported runtimes that are present on disk.
pub fn discover_runtimes(explicit_root: Option<&Path>) -> Vec<RuntimeInstall> {
    let roots = candidate_runtime_roots(explicit_root);
    let mut found = Vec::new();
    for major in SUPPORTED_MAJORS {
        for root in &roots {
            if let Some(runtime) = runtime_in(root, major) {
                found.push(runtime);
                break;
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_runtime_reports_major_and_searched_paths() {
        let empty = std::env::temp_dir().join(format!("clux-empty-runtimes-{}", std::process::id()));
        std::fs::create_dir_all(&empty).unwrap();
        let error = locate_runtime(99, Some(&empty)).unwrap_err();
        let text = error.to_string();
        assert!(text.contains("99"), "{text}");
        let _ = std::fs::remove_dir_all(&empty);
    }

    #[test]
    fn finds_runtime_inside_explicit_root() {
        let root = std::env::temp_dir().join(format!("clux-fake-runtimes-{}", std::process::id()));
        let bin = root.join("21").join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join(java_binary_name()), b"fake").unwrap();
        if java_binary_name() == "java.exe" {
            // Not every platform probe reads a release file; it is optional.
            std::fs::write(root.join("21").join("release"), "JAVA_VERSION=\"21.0.13\"\n").unwrap();
        }
        let runtime = locate_runtime(21, Some(&root)).unwrap();
        assert_eq!(runtime.major, 21);
        assert!(runtime.java_exe.is_file());
        assert_eq!(runtime.java_version.as_deref(), Some("21.0.13"));
        let _ = std::fs::remove_dir_all(&root);
    }
}

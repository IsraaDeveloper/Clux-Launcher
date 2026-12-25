//! Installs a version: downloads and verifies every file, then extracts
//! natives. Already valid files are reused, so re-running is cheap and
//! libraries/assets are shared across instances through the data root.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use reqwest::Client;

use crate::assets::{AssetIndex, object_url};
use crate::download::{CancelFn, DownloadTask, ProgressFn, download_all_cancellable};
use crate::error::{CluxError, IoResultExt, Result};
use crate::manifest::{ensure_version_json, resolve_version_id};
use crate::paths::DataPaths;
use crate::resolver::{ResolvedVersion, resolve_version};
use crate::rules::RuleContext;
use crate::version::{VersionJson, VersionManifest};

const CLIENT_CONCURRENCY: usize = 8;
const ASSET_CONCURRENCY: usize = 16;
const NATIVES_MARKER: &str = ".clux-natives";

/// A native archive selected for extraction.
#[derive(Debug, Clone)]
pub struct NativeArchive {
    pub archive: PathBuf,
    pub exclude: Vec<String>,
}

/// Coarse installation phases, reported before each phase starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallStage {
    Version,
    Files,
    Natives,
    Assets,
}

impl InstallStage {
    pub fn as_str(self) -> &'static str {
        match self {
            InstallStage::Version => "version",
            InstallStage::Files => "files",
            InstallStage::Natives => "natives",
            InstallStage::Assets => "assets",
        }
    }
}

/// Callback notified when the installer enters a new phase.
pub type StageFn = Arc<dyn Fn(InstallStage) + Send + Sync>;

/// Optional hooks for observers of an installation. All fields are optional.
#[derive(Clone, Default)]
pub struct InstallHooks {
    pub progress: Option<ProgressFn>,
    pub stage: Option<StageFn>,
    pub cancel: Option<CancelFn>,
}

impl InstallHooks {
    fn report(&self, stage: InstallStage) {
        if let Some(callback) = &self.stage {
            callback(stage);
        }
    }

    fn check_cancel(&self) -> Result<()> {
        if self.cancel.as_ref().map(|cancel| cancel()).unwrap_or(false) {
            return Err(CluxError::Cancelled);
        }
        Ok(())
    }
}

/// Result of `ensure_installed`.
#[derive(Debug, Clone)]
pub struct InstallReport {
    pub version: VersionJson,
    pub resolved: ResolvedVersion,
    pub files_total: usize,
    pub files_downloaded: usize,
    pub files_skipped: usize,
    pub bytes_downloaded: u64,
    pub total_bytes: u64,
    pub client_jar: Option<PathBuf>,
    /// Absolute classpath: client jar first, then non-native libraries.
    pub classpath: Vec<PathBuf>,
    pub natives_dir: PathBuf,
    pub natives_archives: Vec<NativeArchive>,
    pub asset_index_file: Option<PathBuf>,
    pub asset_index_id: String,
    pub logging_file: Option<PathBuf>,
    pub logging_argument: Option<String>,
}

impl InstallReport {
    pub fn java_major(&self) -> u32 {
        self.resolved.java_major
    }

    /// `(argument template, config path)` for the logging JVM argument.
    pub fn logging(&self) -> Option<(String, PathBuf)> {
        match (&self.logging_argument, &self.logging_file) {
            (Some(argument), Some(file)) => Some((argument.clone(), file.clone())),
            _ => None,
        }
    }
}

fn noop_progress() -> ProgressFn {
    Arc::new(|_| {})
}

/// Ensures the version referred to by `query` (id or wildcard, see
/// [`resolve_version_id`]) is fully installed and ready to launch.
pub async fn ensure_installed(
    client: &Client,
    paths: &DataPaths,
    manifest: &VersionManifest,
    query: &str,
    ctx: &RuleContext,
    progress: Option<ProgressFn>,
) -> Result<InstallReport> {
    let hooks = InstallHooks {
        progress,
        ..Default::default()
    };
    ensure_installed_with_hooks(client, paths, manifest, query, ctx, hooks).await
}

/// Like [`ensure_installed`], with phase and cancellation hooks.
pub async fn ensure_installed_with_hooks(
    client: &Client,
    paths: &DataPaths,
    manifest: &VersionManifest,
    query: &str,
    ctx: &RuleContext,
    hooks: InstallHooks,
) -> Result<InstallReport> {
    let progress = hooks.progress.clone().unwrap_or_else(noop_progress);
    hooks.check_cancel()?;

    let version_id = resolve_version_id(manifest, query)?;
    let entry = manifest
        .find(&version_id)
        .ok_or_else(|| CluxError::VersionNotFound(version_id.clone()))?;

    // 1. Version JSON (verified against the manifest SHA-1).
    hooks.report(InstallStage::Version);
    let json_path = ensure_version_json(client, paths, entry).await?;
    let version: VersionJson =
        serde_json::from_str(&std::fs::read_to_string(&json_path).at(&json_path)?)?;
    let resolved = resolve_version(&version, ctx);
    hooks.check_cancel()?;

    // 2. Client jar, libraries, logging config and asset index.
    hooks.report(InstallStage::Files);
    let mut phase_a: Vec<DownloadTask> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();

    let client_jar = resolved.client.as_ref().map(|artifact| {
        (
            paths.version_jar(&version.id),
            artifact.url.clone(),
            artifact.sha1.clone(),
            artifact.size,
        )
    });
    if let Some((dest, url, sha1, size)) = &client_jar {
        let label = format!("{}.jar", version.id);
        phase_a.push(DownloadTask::new(
            url.clone(),
            dest.clone(),
            sha1.as_deref(),
            *size,
            label,
        ));
        seen.insert(dest.clone());
    }

    for library in &resolved.libraries {
        let dest = paths.library_file(&library.relative_path);
        if !seen.insert(dest.clone()) {
            continue;
        }
        phase_a.push(DownloadTask::new(
            library.url.clone(),
            dest,
            library.sha1.as_deref(),
            library.size,
            library.name.clone(),
        ));
    }

    if let Some(logging) = &resolved.logging {
        let dest = paths.logging_file(&logging.file_id);
        if seen.insert(dest.clone()) {
            phase_a.push(DownloadTask::new(
                logging.url.clone(),
                dest,
                logging.sha1.as_deref(),
                logging.size,
                format!("logging {}", logging.file_id),
            ));
        }
    }

    if let Some(index) = &resolved.asset_index {
        let dest = paths.asset_index_file(&index.id);
        if seen.insert(dest.clone()) {
            phase_a.push(DownloadTask::new(
                index.url.clone(),
                dest,
                index.sha1.as_deref(),
                index.size,
                format!("asset index {}", index.id),
            ));
        }
    }

    let summary_a = download_all_cancellable(
        client,
        phase_a,
        CLIENT_CONCURRENCY,
        progress.clone(),
        hooks.cancel.clone(),
    )
    .await?;
    hooks.check_cancel()?;

    // 3. Natives extraction (skipped when the marker matches the hash).
    hooks.report(InstallStage::Natives);
    let natives_dir = paths.natives_dir(&resolved.natives_hash);
    let natives_extract_dir = resolved.natives_layout.extract_dir(&natives_dir);
    let natives_subdirs = resolved.natives_layout.subdirs.clone();
    let natives_archives: Vec<NativeArchive> = resolved
        .native_libraries()
        .map(|library| NativeArchive {
            archive: paths.library_file(&library.relative_path),
            exclude: library.extract_exclude.clone(),
        })
        .collect();
    let natives_target = natives_dir.clone();
    let natives_hash = resolved.natives_hash.clone();
    let archives_for_task = natives_archives.clone();
    tokio::task::spawn_blocking(move || {
        ensure_natives(
            &natives_target,
            &natives_extract_dir,
            &natives_subdirs,
            &natives_hash,
            &archives_for_task,
        )
    })
    .await
    .map_err(|err| CluxError::Launch(format!("gagal mengekstrak natives: {err}")))??;
    hooks.check_cancel()?;

    // 4. Asset objects, keyed by hash so versions share them.
    let mut report = InstallReport {
        version: version.clone(),
        resolved: resolved.clone(),
        files_total: summary_a.total_files,
        files_downloaded: summary_a.downloaded_files,
        files_skipped: summary_a.skipped_files,
        bytes_downloaded: summary_a.bytes_downloaded,
        total_bytes: summary_a.total_bytes,
        client_jar: client_jar.as_ref().map(|(dest, ..)| dest.clone()),
        classpath: build_classpath(paths, &resolved),
        natives_dir,
        natives_archives,
        asset_index_file: None,
        asset_index_id: resolved
            .asset_index
            .as_ref()
            .map(|index| index.id.clone())
            .or_else(|| version.assets.clone())
            .unwrap_or_else(|| "legacy".to_string()),
        logging_file: resolved
            .logging
            .as_ref()
            .map(|logging| paths.logging_file(&logging.file_id)),
        logging_argument: resolved
            .logging
            .as_ref()
            .map(|logging| logging.argument.clone()),
    };

    if let Some(index_ref) = &resolved.asset_index {
        hooks.check_cancel()?;
        hooks.report(InstallStage::Assets);
        let index_path = paths.asset_index_file(&index_ref.id);
        report.asset_index_file = Some(index_path.clone());
        let index = AssetIndex::parse(&std::fs::read_to_string(&index_path).at(&index_path)?)?;

        let mut asset_tasks: Vec<DownloadTask> = Vec::new();
        let mut seen_assets: HashSet<PathBuf> = HashSet::new();
        for object in index.valid_objects() {
            let dest = paths.asset_object_file(&object.hash);
            if !seen_assets.insert(dest.clone()) {
                continue;
            }
            let short = object.hash.get(..12).unwrap_or(&object.hash).to_string();
            asset_tasks.push(DownloadTask::new(
                object_url(&object.hash),
                dest,
                Some(&object.hash),
                Some(object.size),
                format!("asset {short}"),
            ));
        }

        let summary_b = download_all_cancellable(
            client,
            asset_tasks,
            ASSET_CONCURRENCY,
            progress,
            hooks.cancel.clone(),
        )
        .await?;
        report.files_total += summary_b.total_files;
        report.files_downloaded += summary_b.downloaded_files;
        report.files_skipped += summary_b.skipped_files;
        report.bytes_downloaded += summary_b.bytes_downloaded;
        report.total_bytes += summary_b.total_bytes;
    }

    Ok(report)
}

/// Absolute classpath: client jar (when present), then non-native libraries.
pub fn build_classpath(paths: &DataPaths, resolved: &ResolvedVersion) -> Vec<PathBuf> {
    let mut classpath = Vec::new();
    if resolved.client.is_some() {
        classpath.push(paths.version_jar(&resolved.id));
    }
    for library in resolved.classpath_libraries() {
        classpath.push(paths.library_file(&library.relative_path));
    }
    classpath
}

/// True when the natives folder was already extracted for this hash.
pub fn natives_ready(dir: &Path, hash: &str) -> bool {
    std::fs::read_to_string(dir.join(NATIVES_MARKER))
        .map(|marker| marker.trim() == hash)
        .unwrap_or(false)
}

fn safe_subdir(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && name.len() <= 32
        && !name.contains(['/', '\\', ':'])
}

/// Extracts all native archives into `extract_dir` unless the marker in `dir`
/// already matches `hash`.
///
/// `dir` is the `${natives_directory}` root. `extract_dir` is where JNI
/// libraries must live (the root for older versions, `<root>/java` for 26.4+),
/// and `subdirs` lists the referenced subfolders that must exist.
pub fn ensure_natives(
    dir: &Path,
    extract_dir: &Path,
    subdirs: &[String],
    hash: &str,
    archives: &[NativeArchive],
) -> Result<()> {
    if natives_ready(dir, hash) {
        return Ok(());
    }
    if dir.exists() {
        std::fs::remove_dir_all(dir).at(dir)?;
    }
    std::fs::create_dir_all(extract_dir).at(extract_dir)?;
    for sub in subdirs {
        if !safe_subdir(sub) {
            return Err(CluxError::Archive(format!(
                "subfolder natives tidak aman: {sub}"
            )));
        }
        let path = dir.join(sub);
        std::fs::create_dir_all(&path).at(&path)?;
    }

    for native in archives {
        extract_archive(&native.archive, extract_dir, &native.exclude)?;
    }

    let marker = dir.join(NATIVES_MARKER);
    std::fs::write(&marker, hash.as_bytes()).at(&marker)?;
    Ok(())
}

fn extract_archive(archive: &Path, dest: &Path, exclude: &[String]) -> Result<()> {
    let file = std::fs::File::open(archive).at(archive)?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|err| CluxError::Archive(format!("{}: {err}", archive.display())))?;

    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|err| CluxError::Archive(format!("{}: {err}", archive.display())))?;
        if !entry.is_file() {
            continue;
        }
        let raw_name = entry.name().to_string();
        if raw_name.starts_with("META-INF/") || raw_name.contains('/') && raw_name.ends_with('/') {
            continue;
        }
        if raw_name.contains("..")
            || raw_name.starts_with('/')
            || raw_name.starts_with('\\')
            || raw_name.contains(':')
        {
            continue;
        }
        if exclude.iter().any(|prefix| raw_name.starts_with(prefix)) {
            continue;
        }
        let Some(file_name) = raw_name.rsplit(['/', '\\']).next() else {
            continue;
        };
        if file_name.is_empty() {
            continue;
        }
        let out_path = dest.join(file_name);
        let mut out = std::fs::File::create(&out_path).at(&out_path)?;
        std::io::copy(&mut entry, &mut out).at(&out_path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("clux-install-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let file = std::fs::File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        for (name, data) in entries {
            zip.start_file(*name, options).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn native_class_helper_matches_arch() {
        use crate::resolver::native_classifier_matches_arch;
        assert!(native_classifier_matches_arch("natives-windows", "x86_64"));
        assert!(!native_classifier_matches_arch(
            "natives-windows-arm64",
            "x86_64"
        ));
    }

    #[test]
    fn extracts_natives_flattening_and_skipping_excluded() {
        let dir = temp_dir("natives");
        let archive = dir.join("natives.jar");
        write_zip(
            &archive,
            &[
                ("lwjgl.dll", b"dll-bytes"),
                ("META-INF/MANIFEST.MF", b"manifest"),
                ("sub/dir/glfw.dll", b"glfw-bytes"),
                ("../evil.dll", b"nope"),
            ],
        );
        let dest = dir.join("out");
        let archives = vec![NativeArchive {
            archive: archive.clone(),
            exclude: Vec::new(),
        }];

        ensure_natives(&dest, &dest, &[], "hash-1", &archives).unwrap();
        assert!(natives_ready(&dest, "hash-1"));
        assert_eq!(std::fs::read(dest.join("lwjgl.dll")).unwrap(), b"dll-bytes");
        assert_eq!(std::fs::read(dest.join("glfw.dll")).unwrap(), b"glfw-bytes");
        assert!(!dest.join("META-INF").exists());
        assert!(!dest.join("evil.dll").exists());

        // A stale marker/hash forces a clean re-extraction.
        std::fs::write(dest.join("lwjgl.dll"), b"old").unwrap();
        ensure_natives(&dest, &dest, &[], "hash-2", &archives).unwrap();
        assert!(natives_ready(&dest, "hash-2"));
        assert_eq!(std::fs::read(dest.join("lwjgl.dll")).unwrap(), b"dll-bytes");
        assert!(!natives_ready(&dest, "hash-1"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extracts_26_4_natives_into_java_subfolder_and_creates_work_dirs() {
        let dir = temp_dir("natives-26");
        let archive = dir.join("natives.jar");
        write_zip(
            &archive,
            &[
                ("lwjgl.dll", b"lwjgl"),
                ("SDL3.dll", b"sdl3"),
                ("META-INF/MANIFEST.MF", b"manifest"),
            ],
        );
        let archives = vec![NativeArchive {
            archive,
            exclude: Vec::new(),
        }];

        let text = std::fs::read_to_string(format!(
            "{}/tests/fixtures/26.4.1.json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let version: VersionJson = serde_json::from_str(&text).unwrap();
        let resolved = resolve_version(&version, &RuleContext::windows_x64());
        let root = dir.join("root");
        let extract = resolved.natives_layout.extract_dir(&root);

        ensure_natives(
            &root,
            &extract,
            &resolved.natives_layout.subdirs,
            &resolved.natives_hash,
            &archives,
        )
        .unwrap();
        assert!(natives_ready(&root, &resolved.natives_hash));
        assert_eq!(std::fs::read(extract.join("lwjgl.dll")).unwrap(), b"lwjgl");
        assert_eq!(std::fs::read(extract.join("SDL3.dll")).unwrap(), b"sdl3");
        assert!(!root.join("lwjgl.dll").exists());
        assert!(!root.join("META-INF").exists());
        for sub in ["java", "jna", "lwjgl", "netty"] {
            assert!(root.join(sub).is_dir(), "folder {sub} hilang");
        }

        // Unsafe folder names are rejected.
        let bad = ensure_natives(
            &root,
            &extract,
            &["../escape".to_string()],
            "other",
            &archives,
        );
        assert!(bad.is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn classpath_starts_with_client_jar_then_libraries() {
        let paths = DataPaths::new(r"D:\Clux");
        let version: VersionJson = serde_json::from_str(
            &std::fs::read_to_string(format!(
                "{}/tests/fixtures/1.21.11.json",
                env!("CARGO_MANIFEST_DIR")
            ))
            .unwrap(),
        )
        .unwrap();
        let resolved = resolve_version(&version, &RuleContext::windows_x64());
        let classpath = build_classpath(&paths, &resolved);
        assert_eq!(classpath[0], paths.version_jar("1.21.11"));
        assert_eq!(classpath.len(), 1 + resolved.classpath_libraries().count());
        assert!(
            classpath
                .iter()
                .all(|entry| entry.starts_with(paths.libraries_dir())
                    || entry == &paths.version_jar("1.21.11"))
        );
        assert!(
            !classpath
                .iter()
                .any(|entry| entry.to_string_lossy().contains("natives-"))
        );
    }
}

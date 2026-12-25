//! Turns a version JSON into concrete libraries, natives, assets and logging
//! files for the current rule context.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use sha1::{Digest, Sha1};

use crate::rules::{RuleContext, rules_allow};
use crate::version::{
    Argument, ArgumentValue, Artifact, AssetIndexRef, Library, LoggingClient, VersionJson,
};

/// Default Maven repository for libraries without an explicit URL.
pub const LIBRARIES_URL: &str = "https://libraries.minecraft.net/";

/// A library selected for download.
#[derive(Debug, Clone)]
pub struct ResolvedLibrary {
    /// Maven coordinates, e.g. `org.lwjgl:lwjgl:3.3.3:natives-windows`.
    pub name: String,
    /// Path relative to the libraries directory.
    pub relative_path: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    /// Native archive: extracted into the natives directory and kept off the
    /// classpath.
    pub is_native: bool,
    /// Legacy `extract.exclude` prefixes.
    pub extract_exclude: Vec<String>,
}

/// Logging configuration referenced by a version.
#[derive(Debug, Clone)]
pub struct ResolvedLogging {
    /// Template such as `-Dlog4j.configurationFile=${path}`.
    pub argument: String,
    /// File name under `assets/logging/`.
    pub file_id: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

/// How a version expects its natives directory to be laid out.
///
/// Older versions point `-Djava.library.path` at `${natives_directory}` and
/// load every DLL from the flattened root. 26.4+ splits the directory into
/// subfolders (`java`, `jna`, `lwjgl`, `netty`); native DLLs must be extracted
/// into `java/`, and the other folders are working directories for the runtime
/// libraries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NativesLayout {
    /// Subfolder named by `-Djava.library.path=${natives_directory}/<sub>`.
    pub java_subdir: Option<String>,
    /// Every distinct `${natives_directory}/<sub>` folder referenced by the
    /// JVM arguments, in order of first appearance.
    pub subdirs: Vec<String>,
}

impl NativesLayout {
    /// Directory that flattened native DLLs must be extracted into.
    pub fn extract_dir(&self, natives_root: &Path) -> PathBuf {
        match &self.java_subdir {
            Some(sub) => natives_root.join(sub),
            None => natives_root.to_path_buf(),
        }
    }
}

/// Everything needed from a version JSON for downloading and launching.
#[derive(Debug, Clone)]
pub struct ResolvedVersion {
    pub id: String,
    pub version_type: String,
    pub main_class: String,
    pub java_major: u32,
    /// Client jar (absent only on ancient versions).
    pub client: Option<Artifact>,
    /// Selected libraries: classpath entries plus native archives.
    pub libraries: Vec<ResolvedLibrary>,
    /// Asset index to download and read.
    pub asset_index: Option<AssetIndexRef>,
    pub logging: Option<ResolvedLogging>,
    /// Natives folder structure required by the version's JVM arguments.
    pub natives_layout: NativesLayout,
    /// Stable identifier for the natives folder of this version+context.
    pub natives_hash: String,
}

impl ResolvedVersion {
    /// Non-native libraries in classpath order.
    pub fn classpath_libraries(&self) -> impl Iterator<Item = &ResolvedLibrary> {
        self.libraries.iter().filter(|library| !library.is_native)
    }

    /// Native archives to extract, in resolution order.
    pub fn native_libraries(&self) -> impl Iterator<Item = &ResolvedLibrary> {
        self.libraries.iter().filter(|library| library.is_native)
    }
}

/// Converts `group:artifact:version[:classifier][@ext]` into a Maven path.
pub fn maven_path(coordinates: &str) -> Option<String> {
    let (coords, extension) = match coordinates.split_once('@') {
        Some((coords, ext)) if !ext.is_empty() => (coords, ext),
        _ => (coordinates, "jar"),
    };
    let mut parts = coords.split(':');
    let group = parts.next()?.trim();
    let artifact = parts.next()?.trim();
    let version = parts.next()?.trim();
    let classifier = parts
        .next()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if group.is_empty() || artifact.is_empty() || version.is_empty() {
        return None;
    }
    let mut file = format!("{artifact}-{version}");
    if let Some(classifier) = classifier {
        file.push('-');
        file.push_str(classifier);
    }
    file.push('.');
    file.push_str(extension);
    Some(format!(
        "{}/{artifact}/{version}/{file}",
        group.replace('.', "/")
    ))
}

/// Resolves a version JSON against `ctx` (OS, arch, features).
pub fn resolve_version(version: &VersionJson, ctx: &RuleContext) -> ResolvedVersion {
    let mut libraries: Vec<ResolvedLibrary> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    let mut push_library = |library: ResolvedLibrary, seen: &mut HashSet<String>| {
        if seen.insert(library.relative_path.clone()) {
            libraries.push(library);
        }
    };

    for library in &version.libraries {
        if !rules_allow(library.rules.as_deref(), ctx) {
            continue;
        }
        // Newer manifests list native jars as their own library entries with a
        // `natives-*` classifier. Their rules only check the OS name, so the
        // architecture suffix has to be filtered here.
        if let Some(classifier) = maven_classifier(&library.name) {
            if classifier.starts_with("natives-")
                && !native_classifier_matches_arch(classifier, &ctx.os_arch)
            {
                continue;
            }
        }

        if let Some(artifact) = library.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
            if let Some(resolved) = resolve_artifact(library, artifact, ctx) {
                push_library(resolved, &mut seen);
            }
        }

        // Legacy natives: `natives: { "windows": "natives-windows-${arch}" }`
        // pointing at a classifier in `downloads.classifiers`.
        if let Some(template) = library
            .natives
            .as_ref()
            .and_then(|natives| natives.get(&ctx.os_name))
        {
            let classifier =
                template.replace("${arch}", if ctx.os_arch == "x86" { "32" } else { "64" });
            if let Some(artifact) = library
                .downloads
                .as_ref()
                .and_then(|downloads| downloads.classifiers.as_ref())
                .and_then(|classifiers| classifiers.get(&classifier))
            {
                if let Some(resolved) = resolve_native_artifact(library, artifact, &classifier) {
                    push_library(resolved, &mut seen);
                }
            }
        }
    }

    let client = version.downloads.as_ref().and_then(|d| d.client.clone());

    let asset_index = version
        .asset_index
        .clone()
        .filter(|index| !index.url.is_empty());

    let logging = version
        .logging
        .as_ref()
        .and_then(|logging| logging.client.as_ref())
        .and_then(resolve_logging);

    let natives_layout = natives_layout(version, ctx);
    let natives_hash = compute_natives_hash(&version.id, &libraries, &natives_layout);

    ResolvedVersion {
        id: version.id.clone(),
        version_type: version.version_type.clone(),
        main_class: version.main_class.clone(),
        java_major: version.java_major(),
        client,
        libraries,
        asset_index,
        logging,
        natives_layout,
        natives_hash,
    }
}

/// JVM argument values that apply to `ctx`, in manifest order.
fn jvm_argument_values<'a>(version: &'a VersionJson, ctx: &RuleContext) -> Vec<&'a str> {
    let mut out = Vec::new();
    let Some(arguments) = &version.arguments else {
        return out;
    };
    for entry in &arguments.jvm {
        match entry {
            Argument::Plain(value) => out.push(value.as_str()),
            Argument::Conditional { rules, value } => {
                if !rules_allow(Some(rules), ctx) {
                    continue;
                }
                match value {
                    ArgumentValue::One(one) => out.push(one.as_str()),
                    ArgumentValue::Many(many) => out.extend(many.iter().map(String::as_str)),
                }
            }
        }
    }
    out
}

/// First path segment after `${natives_directory}/` in `value`, if any.
fn natives_subdir_from_placeholder(value: &str) -> Option<String> {
    const PLACEHOLDER: &str = "${natives_directory}";
    let mut rest = value;
    while let Some(index) = rest.find(PLACEHOLDER) {
        let after = &rest[index + PLACEHOLDER.len()..];
        if let Some(tail) = after.strip_prefix('/').or_else(|| after.strip_prefix('\\')) {
            let tail = tail.trim_start_matches(['/', '\\']);
            if !tail.is_empty() {
                let segment = tail.split(['/', '\\']).next().unwrap_or(tail);
                if is_safe_subdir(segment) {
                    return Some(segment.to_string());
                }
            }
        }
        if after.is_empty() {
            break;
        }
        rest = after;
    }
    None
}

fn is_safe_subdir(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && name.len() <= 32
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.'))
}

/// Derives the natives folder layout from the version's JVM arguments.
///
/// `-Djava.library.path=${natives_directory}/java` (26.4+) marks the folder
/// where the JVM looks for JNI libraries; every `${natives_directory}/<sub>`
/// reference is collected so the installer can create those folders.
pub fn natives_layout(version: &VersionJson, ctx: &RuleContext) -> NativesLayout {
    let mut layout = NativesLayout::default();
    for value in jvm_argument_values(version, ctx) {
        if let Some(path) = value.strip_prefix("-Djava.library.path=") {
            if layout.java_subdir.is_none() {
                if let Some(sub) = natives_subdir_from_placeholder(path) {
                    layout.java_subdir = Some(sub.clone());
                    if !layout.subdirs.contains(&sub) {
                        layout.subdirs.push(sub);
                    }
                }
            }
            continue;
        }
        if let Some(sub) = natives_subdir_from_placeholder(value) {
            if !layout.subdirs.contains(&sub) {
                layout.subdirs.push(sub);
            }
        }
    }
    layout
}

/// Classifier part of a Maven coordinate, if any.
pub fn maven_classifier(coordinates: &str) -> Option<&str> {
    let coords = coordinates.split('@').next().unwrap_or(coordinates);
    let mut parts = coords.split(':');
    let _group = parts.next()?;
    let _artifact = parts.next()?;
    let _version = parts.next()?;
    let classifier = parts.next()?;
    if classifier.is_empty() {
        None
    } else {
        Some(classifier)
    }
}

/// Whether a `natives-*` classifier targets the given architecture.
///
/// `natives-windows` (without suffix) is the x64 build. LWJGL 3 ships the
/// arm64/x86 builds as separate jars whose library rules do not mention the
/// architecture, so this check is required to keep foreign DLLs out.
pub fn native_classifier_matches_arch(classifier: &str, os_arch: &str) -> bool {
    if !classifier.starts_with("natives-") {
        return true;
    }
    let lower = classifier.to_ascii_lowercase();
    if lower.ends_with("-arm64") {
        os_arch.eq_ignore_ascii_case("arm64")
    } else if lower.ends_with("-x86") {
        os_arch.eq_ignore_ascii_case("x86")
    } else {
        os_arch.eq_ignore_ascii_case("x86_64")
    }
}

fn resolve_artifact(
    library: &Library,
    artifact: &Artifact,
    ctx: &RuleContext,
) -> Option<ResolvedLibrary> {
    let relative_path = match artifact.path.as_deref().filter(|path| !path.is_empty()) {
        Some(path) => path.to_string(),
        None => maven_path(&library.name)?,
    };
    let url = if artifact.url.is_empty() {
        let base = library
            .url
            .as_deref()
            .unwrap_or(LIBRARIES_URL)
            .trim_end_matches('/');
        format!("{base}/{relative_path}")
    } else {
        artifact.url.clone()
    };
    let is_native = maven_classifier(&library.name)
        .map(|classifier| {
            classifier.starts_with("natives-")
                && native_classifier_matches_arch(classifier, &ctx.os_arch)
        })
        .unwrap_or(false);
    Some(ResolvedLibrary {
        name: library.name.clone(),
        relative_path,
        url,
        sha1: artifact
            .sha1
            .clone()
            .filter(|value| !value.is_empty())
            .or_else(|| library.sha1.clone()),
        size: artifact.size.or(library.size),
        is_native,
        extract_exclude: library
            .extract
            .as_ref()
            .map(|extract| extract.exclude.clone())
            .unwrap_or_default(),
    })
}

fn resolve_native_artifact(
    library: &Library,
    artifact: &Artifact,
    classifier: &str,
) -> Option<ResolvedLibrary> {
    let relative_path = match artifact.path.as_deref().filter(|path| !path.is_empty()) {
        Some(path) => path.to_string(),
        None => {
            // Derive the classifier path from `group:artifact:version`.
            let base = library.name.split('@').next()?;
            let parts: Vec<&str> = base.split(':').collect();
            if parts.len() < 3 {
                return None;
            }
            let mut with_classifier =
                format!("{}:{}:{}:{}", parts[0], parts[1], parts[2], classifier);
            if let Some(ext) = base.split_once('@').map(|(_, ext)| ext) {
                with_classifier.push('@');
                with_classifier.push_str(ext);
            }
            maven_path(&with_classifier)?
        }
    };
    let url = if artifact.url.is_empty() {
        let base = library
            .url
            .as_deref()
            .unwrap_or(LIBRARIES_URL)
            .trim_end_matches('/');
        format!("{base}/{relative_path}")
    } else {
        artifact.url.clone()
    };
    Some(ResolvedLibrary {
        name: format!("{}:{}", library.name, classifier),
        relative_path,
        url,
        sha1: artifact.sha1.clone().filter(|value| !value.is_empty()),
        size: artifact.size,
        is_native: true,
        extract_exclude: library
            .extract
            .as_ref()
            .map(|extract| extract.exclude.clone())
            .unwrap_or_default(),
    })
}

fn resolve_logging(client: &LoggingClient) -> Option<ResolvedLogging> {
    let file = &client.file;
    let file_id = file
        .path
        .clone()
        .filter(|path| !path.is_empty())
        .or_else(|| file.url.rsplit('/').next().map(str::to_string))?;
    if file.url.is_empty() {
        return None;
    }
    Some(ResolvedLogging {
        argument: client.argument.clone(),
        file_id,
        url: file.url.clone(),
        sha1: file.sha1.clone().filter(|value| !value.is_empty()),
        size: file.size,
    })
}

/// Deterministic hash of the version id and its native archives. The natives
/// directory is keyed by this so different versions never mix DLLs.
fn compute_natives_hash(
    version_id: &str,
    libraries: &[ResolvedLibrary],
    layout: &NativesLayout,
) -> String {
    let mut hasher = Sha1::new();
    hasher.update(version_id.as_bytes());
    hasher.update(b"\nlayout:");
    hasher.update(layout.java_subdir.as_deref().unwrap_or("").as_bytes());
    for sub in &layout.subdirs {
        hasher.update(b"\0");
        hasher.update(sub.as_bytes());
    }
    for library in libraries {
        if library.is_native {
            hasher.update(b"\n");
            hasher.update(library.relative_path.as_bytes());
            for exclude in &library.extract_exclude {
                hasher.update(b"\0");
                hasher.update(exclude.as_bytes());
            }
        }
    }
    let digest = hex::encode(hasher.finalize());
    digest[..16].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_windows_native_set(resolved: &ResolvedVersion) {
        let natives: Vec<&str> = resolved
            .native_libraries()
            .map(|l| l.name.as_str())
            .collect();
        assert!(!natives.is_empty(), "harus ada native library");
        for name in &natives {
            assert!(
                !name.ends_with("-arm64") && !name.ends_with("-x86"),
                "native untuk arsitektur lain ikut terpilih: {name}"
            );
        }
        for library in &resolved.libraries {
            assert!(
                !library.relative_path.contains("natives-linux")
                    && !library.relative_path.contains("natives-macos")
                    && !library.relative_path.contains("natives-osx"),
                "native OS lain ikut terpilih: {}",
                library.name
            );
        }
        for library in resolved.classpath_libraries() {
            assert!(
                !library.name.contains(":natives-"),
                "arsip native tidak boleh masuk classpath: {}",
                library.name
            );
        }
    }

    #[test]
    fn maven_path_converts_coordinates() {
        assert_eq!(
            maven_path("org.lwjgl:lwjgl:3.3.3").unwrap(),
            "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar"
        );
        assert_eq!(
            maven_path("org.lwjgl:lwjgl:3.3.3:natives-windows").unwrap(),
            "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar"
        );
        assert_eq!(
            maven_path("com.example:lib:1.0@zip").unwrap(),
            "com/example/lib/1.0/lib-1.0.zip"
        );
        assert!(maven_path("broken").is_none());
    }

    #[test]
    fn arch_filter_accepts_only_matching_natives() {
        assert!(native_classifier_matches_arch("natives-windows", "x86_64"));
        assert!(!native_classifier_matches_arch(
            "natives-windows-arm64",
            "x86_64"
        ));
        assert!(!native_classifier_matches_arch(
            "natives-windows-x86",
            "x86_64"
        ));
        assert!(native_classifier_matches_arch(
            "natives-windows-arm64",
            "arm64"
        ));
        assert!(!native_classifier_matches_arch("natives-windows", "arm64"));
        assert!(native_classifier_matches_arch("natives-linux", "x86_64"));
        assert!(native_classifier_matches_arch("some-classifier", "x86_64"));
    }

    #[test]
    fn resolves_fixture_versions_for_windows_x64() {
        for (file, expected_major) in [
            ("1.20.4.json", 17u32),
            ("1.21.4.json", 21),
            ("1.21.11.json", 21),
            ("26.1.2.json", 25),
            ("26.4.1.json", 25),
        ] {
            let path = format!("{}/tests/fixtures/{}", env!("CARGO_MANIFEST_DIR"), file);
            let text = std::fs::read_to_string(&path).unwrap();
            let version: VersionJson = serde_json::from_str(&text).unwrap();
            let resolved = resolve_version(&version, &RuleContext::windows_x64());

            assert_eq!(resolved.java_major, expected_major, "{file}");
            assert_eq!(resolved.main_class, "net.minecraft.client.main.Main");
            assert!(resolved.client.is_some(), "{file}");
            assert!(resolved.asset_index.is_some(), "{file}");
            assert!(resolved.logging.is_some(), "{file}");
            assert_windows_native_set(&resolved);

            if file == "26.4.1.json" {
                assert_eq!(resolved.natives_layout.java_subdir.as_deref(), Some("java"));
                assert_eq!(
                    resolved.natives_layout.subdirs,
                    vec!["java", "jna", "lwjgl", "netty"]
                );
            } else {
                assert_eq!(resolved.natives_layout.java_subdir, None, "{file}");
                assert!(resolved.natives_layout.subdirs.is_empty(), "{file}");
            }

            for library in &resolved.libraries {
                assert!(
                    library.url.starts_with("https://"),
                    "{}: {}",
                    library.name,
                    library.url
                );
                assert!(library.relative_path.ends_with(".jar"), "{}", library.name);
                assert!(library.sha1.is_some(), "sha1 hilang untuk {}", library.name);
                assert!(library.size.is_some(), "size hilang untuk {}", library.name);
            }

            // Natives must be independent from the assets and the client jar.
            let rgl = resolved
                .native_libraries()
                .find(|l| l.name.starts_with("org.lwjgl:lwjgl:"))
                .expect("lwjgl natives");
            assert!(rgl.relative_path.contains("natives-windows.jar"));
            let jar = resolved
                .classpath_libraries()
                .find(|l| l.name.starts_with("org.lwjgl:lwjgl:"))
                .expect("lwjgl jar");
            assert!(jar.relative_path.starts_with("org/lwjgl/lwjgl/"));
        }
    }

    #[test]
    fn natives_hash_changes_with_version_and_is_stable() {
        let text = std::fs::read_to_string(format!(
            "{}/tests/fixtures/1.21.11.json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let mut version: VersionJson = serde_json::from_str(&text).unwrap();
        let ctx = RuleContext::windows_x64();
        let first = resolve_version(&version, &ctx);
        let second = resolve_version(&version, &ctx);
        assert_eq!(first.natives_hash, second.natives_hash);
        assert_eq!(first.natives_hash.len(), 16);

        version.id = "1.21.12".to_string();
        let renamed = resolve_version(&version, &ctx);
        assert_ne!(first.natives_hash, renamed.natives_hash);
    }

    #[test]
    fn natives_layout_ignores_arguments_for_other_operating_systems() {
        let raw = r#"{
            "id": "26.4.2",
            "type": "release",
            "mainClass": "net.minecraft.client.main.Main",
            "arguments": {
                "jvm": [
                    {"rules": [{"action": "allow", "os": {"name": "osx"}}], "value": ["-Djava.library.path=${natives_directory}/macos-only", "-Dfoo=${natives_directory}/bar"]},
                    "-Djava.library.path=${natives_directory}/java",
                    "--enable-native-access=ALL-UNNAMED",
                    "-Dorg.lwjgl.system.SharedLibraryExtractPath=${natives_directory}/lwjgl"
                ],
                "game": []
            }
        }"#;
        let version: VersionJson = serde_json::from_str(raw).unwrap();
        let layout = natives_layout(&version, &RuleContext::windows_x64());
        assert_eq!(layout.java_subdir.as_deref(), Some("java"));
        assert_eq!(layout.subdirs, vec!["java", "lwjgl"]);
        let root = PathBuf::from(r"D:\Clux\natives\abc");
        assert_eq!(layout.extract_dir(&root), root.join("java"));
        assert_eq!(NativesLayout::default().extract_dir(&root), root);
    }

    #[test]
    fn legacy_natives_classifier_is_extracted_not_put_on_classpath() {
        let raw = r#"{
            "id": "1.8.9",
            "type": "release",
            "mainClass": "net.minecraft.client.main.Main",
            "libraries": [
                {
                    "name": "org.lwjgl.lwjgl:lwjgl-platform:2.9.4",
                    "natives": {"windows": "natives-windows-${arch}"},
                    "extract": {"exclude": ["META-INF/"]},
                    "downloads": {
                        "artifact": {"path": "org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4.jar", "url": "https://example.invalid/a.jar", "sha1": "aa", "size": 1},
                        "classifiers": {
                            "natives-windows-64": {"path": "org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-windows-64.jar", "url": "https://example.invalid/b.jar", "sha1": "bb", "size": 2}
                        }
                    }
                }
            ]
        }"#;
        let version: VersionJson = serde_json::from_str(raw).unwrap();
        let resolved = resolve_version(&version, &RuleContext::windows_x64());
        assert_eq!(resolved.libraries.len(), 2);
        assert_eq!(resolved.classpath_libraries().count(), 1);
        let native = resolved.native_libraries().next().unwrap();
        assert_eq!(native.url, "https://example.invalid/b.jar");
        assert_eq!(native.extract_exclude, vec!["META-INF/".to_string()]);
        assert_eq!(
            native.name,
            "org.lwjgl.lwjgl:lwjgl-platform:2.9.4:natives-windows-64"
        );
    }
}

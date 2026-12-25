//! Mojang version manifest: fetch, cache, resolve aliases and version JSONs.

use std::path::Path;

use reqwest::Client;

use crate::download::download_verified;
use crate::error::{CluxError, IoResultExt, Result};
use crate::paths::DataPaths;
use crate::version::{ManifestVersion, VersionManifest};

/// Official version manifest endpoint.
pub const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

/// Fetches the manifest from Mojang and writes a cache copy. If the network
/// fails, a valid cached copy is used instead.
pub async fn fetch_manifest(client: &Client, paths: &DataPaths) -> Result<VersionManifest> {
    match fetch_manifest_remote(client, paths).await {
        Ok(manifest) => Ok(manifest),
        Err(network_error) => load_cached_manifest(paths).map_err(|_| network_error),
    }
}

async fn fetch_manifest_remote(client: &Client, paths: &DataPaths) -> Result<VersionManifest> {
    let response = client
        .get(MANIFEST_URL)
        .send()
        .await
        .map_err(|err| CluxError::Http(format!("gagal mengambil manifest Mojang: {err}")))?;
    let status = response.status();
    if !status.is_success() {
        return Err(CluxError::Http(format!(
            "manifest Mojang mengembalikan HTTP {}",
            status.as_u16()
        )));
    }
    let body = response
        .text()
        .await
        .map_err(|err| CluxError::Http(format!("gagal membaca manifest Mojang: {err}")))?;
    let manifest: VersionManifest = serde_json::from_str(&body)?;

    let cache = paths.manifest_cache();
    if let Some(parent) = cache.parent() {
        tokio::fs::create_dir_all(parent).await.at(parent)?;
    }
    tokio::fs::write(&cache, body.as_bytes()).await.at(&cache)?;
    Ok(manifest)
}

/// Loads the cached manifest, if present and valid.
pub fn load_cached_manifest(paths: &DataPaths) -> Result<VersionManifest> {
    let cache = paths.manifest_cache();
    let raw = std::fs::read_to_string(&cache).at(&cache)?;
    Ok(serde_json::from_str(&raw)?)
}

/// Resolves a user query to an exact version id.
///
/// Supported forms:
/// - an exact id (`1.21.11`)
/// - `latest` / `release` → newest release
/// - `snapshot` → newest snapshot
/// - a wildcard such as `1.21.x` or `26.4.x` → newest release matching the prefix
pub fn resolve_version_id(manifest: &VersionManifest, query: &str) -> Result<String> {
    let query = query.trim();
    if query.is_empty() {
        return Err(CluxError::VersionNotFound("(kosong)".to_string()));
    }

    let lowered = query.to_ascii_lowercase();
    if lowered == "latest" || lowered == "release" {
        return Ok(manifest.latest.release.clone());
    }
    if lowered == "snapshot" {
        return Ok(manifest.latest.snapshot.clone());
    }

    if manifest.find(query).is_some() {
        return Ok(query.to_string());
    }

    let prefix = query
        .strip_suffix(".x")
        .or_else(|| query.strip_suffix(".*"))
        .or_else(|| query.strip_suffix('*'));
    if let Some(prefix) = prefix {
        let prefix = prefix.trim_end_matches('.');
        if !prefix.is_empty() {
            let dotted = format!("{prefix}.");
            let matches =
                |entry: &&ManifestVersion| entry.id == prefix || entry.id.starts_with(&dotted);
            if let Some(entry) = manifest
                .versions
                .iter()
                .filter(|entry| entry.version_type == "release")
                .find(matches)
            {
                return Ok(entry.id.clone());
            }
            if let Some(entry) = manifest.versions.iter().find(matches) {
                return Ok(entry.id.clone());
            }
        }
    }

    Err(CluxError::VersionNotFound(query.to_string()))
}

/// Ensures `versions/<id>/<id>.json` exists and matches the manifest SHA-1.
/// Returns the path to the verified file.
pub async fn ensure_version_json(
    client: &Client,
    paths: &DataPaths,
    entry: &ManifestVersion,
) -> Result<std::path::PathBuf> {
    let dest = paths.version_json(&entry.id);
    let label = format!("{}.json", entry.id);
    download_verified(
        client,
        &entry.url,
        &dest,
        entry.sha1.as_deref(),
        None,
        &label,
    )
    .await?;
    Ok(dest)
}

/// Downloads (or reuses) the version JSON and parses it.
pub async fn fetch_version_json(
    client: &Client,
    paths: &DataPaths,
    entry: &ManifestVersion,
) -> Result<crate::version::VersionJson> {
    let path = ensure_version_json(client, paths, entry).await?;
    let raw = std::fs::read_to_string(&path).at(&path)?;
    Ok(serde_json::from_str(&raw)?)
}

/// Reads a previously downloaded version JSON from the data directory.
pub fn load_version_json(
    paths: &DataPaths,
    version_id: &str,
) -> Result<crate::version::VersionJson> {
    let path = paths.version_json(version_id);
    let raw = std::fs::read_to_string(&path).at(&path)?;
    Ok(serde_json::from_str(&raw)?)
}

/// Loads the manifest, preferring the on-disk cache unless `refresh` is true
/// (or the cache is missing/invalid). A refresh still falls back to the cache
/// when Mojang cannot be reached.
pub async fn load_manifest(
    client: &Client,
    paths: &DataPaths,
    refresh: bool,
) -> Result<VersionManifest> {
    if !refresh {
        if let Ok(cached) = load_cached_manifest(paths) {
            return Ok(cached);
        }
    }
    fetch_manifest(client, paths).await
}

/// Checks whether a version JSON is already present for `version_id`.
pub fn has_version_json(paths: &DataPaths, version_id: &str) -> bool {
    Path::new(&paths.version_json(version_id)).is_file()
}

/// True when both the version JSON and the client jar exist on disk. Used by
/// the UI to show which versions are installed; the downloader still verifies
/// every file before launching.
pub fn version_is_installed(paths: &DataPaths, version_id: &str) -> bool {
    has_version_json(paths, version_id) && paths.version_jar(version_id).is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(ids: &[(&str, &str)]) -> VersionManifest {
        VersionManifest {
            latest: crate::version::LatestVersions {
                release: "26.4.1".to_string(),
                snapshot: "26.4.1".to_string(),
            },
            versions: ids
                .iter()
                .map(|(id, kind)| ManifestVersion {
                    id: (*id).to_string(),
                    version_type: (*kind).to_string(),
                    url: format!("https://example.invalid/{id}.json"),
                    time: None,
                    release_time: None,
                    sha1: None,
                    compliance_level: None,
                })
                .collect(),
        }
    }

    #[test]
    fn resolves_exact_and_aliases() {
        let m = manifest(&[
            ("26.4.1", "release"),
            ("26.4.1-rc-4", "snapshot"),
            ("1.21.11", "release"),
            ("1.21.10", "release"),
            ("1.21.2", "release"),
            ("26.1.2", "release"),
        ]);
        assert_eq!(resolve_version_id(&m, "1.21.2").unwrap(), "1.21.2");
        assert_eq!(resolve_version_id(&m, "latest").unwrap(), "26.4.1");
        assert_eq!(resolve_version_id(&m, "snapshot").unwrap(), "26.4.1");
        assert_eq!(resolve_version_id(&m, "1.21.x").unwrap(), "1.21.11");
        assert_eq!(resolve_version_id(&m, "26.4.x").unwrap(), "26.4.1");
        assert_eq!(resolve_version_id(&m, "26.x").unwrap(), "26.4.1");
        assert!(matches!(
            resolve_version_id(&m, "9.9.9"),
            Err(CluxError::VersionNotFound(_))
        ));
    }
}

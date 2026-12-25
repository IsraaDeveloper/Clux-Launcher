//! Concurrent downloader with SHA-1 verification and progress callbacks.

use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::{StreamExt, stream};
use reqwest::Client;
use sha1::{Digest, Sha1};
use tokio::io::AsyncWriteExt;

use crate::error::{CluxError, IoResultExt, Result};

/// A single file to download. `dest` is the final absolute path.
#[derive(Debug, Clone)]
pub struct DownloadTask {
    pub url: String,
    pub dest: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    /// Human readable name shown in progress output.
    pub label: String,
}

impl DownloadTask {
    pub fn new(
        url: impl Into<String>,
        dest: impl Into<PathBuf>,
        sha1: Option<&str>,
        size: Option<u64>,
        label: impl Into<String>,
    ) -> Self {
        Self {
            url: url.into(),
            dest: dest.into(),
            sha1: sha1
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_lowercase),
            size,
            label: label.into(),
        }
    }
}

/// Snapshot passed to the progress callback every time a file completes.
#[derive(Debug, Clone, Default)]
pub struct DownloadProgress {
    pub total_files: usize,
    pub completed_files: usize,
    pub downloaded_files: usize,
    pub skipped_files: usize,
    pub failed_files: usize,
    pub total_bytes: u64,
    pub done_bytes: u64,
    pub current_label: Option<String>,
}

impl DownloadProgress {
    /// 0.0–1.0, preferring byte progress when sizes are known.
    pub fn fraction(&self) -> f64 {
        if self.total_bytes > 0 {
            (self.done_bytes as f64 / self.total_bytes as f64).clamp(0.0, 1.0)
        } else if self.total_files > 0 {
            (self.completed_files as f64 / self.total_files as f64).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct DownloadSummary {
    pub total_files: usize,
    pub downloaded_files: usize,
    pub skipped_files: usize,
    pub failed_files: usize,
    pub bytes_downloaded: u64,
    pub total_bytes: u64,
    pub duration_ms: u128,
}

/// Progress callback type. It may be called from the downloader task and must
/// be cheap; heavy work should be handed off elsewhere.
pub type ProgressFn = Arc<dyn Fn(DownloadProgress) + Send + Sync>;

/// Cooperative cancellation callback: returning `true` aborts the download.
pub type CancelFn = Arc<dyn Fn() -> bool + Send + Sync>;

fn cancelled(cancel: Option<&CancelFn>) -> bool {
    cancel.map(|cancel| cancel()).unwrap_or(false)
}

fn cancel_error() -> CluxError {
    CluxError::Cancelled
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutcomeKind {
    Downloaded,
    Skipped,
}

#[derive(Debug, Clone, Copy)]
struct Outcome {
    kind: OutcomeKind,
    bytes: u64,
}

/// Computes the SHA-1 of a file as lowercase hex.
pub fn sha1_file(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path).at(path)?;
    let mut hasher = Sha1::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).at(path)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// True when `path` exists and matches the expected SHA-1 (or size when no
/// SHA-1 is known). Files without any expected checksum are accepted as-is.
pub fn verify_file(path: &Path, sha1: Option<&str>, size: Option<u64>) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    let expected = sha1.map(str::trim).filter(|value| !value.is_empty());
    match expected {
        Some(expected) => match sha1_file(path) {
            Ok(actual) => actual.eq_ignore_ascii_case(expected),
            Err(_) => false,
        },
        None => match size {
            Some(size) => metadata.len() == size,
            None => true,
        },
    }
}

fn temp_path(dest: &Path) -> PathBuf {
    let mut name = dest.as_os_str().to_os_string();
    name.push(".part");
    PathBuf::from(name)
}

async fn try_download(
    client: &Client,
    task: &DownloadTask,
    tmp: &Path,
    cancel: Option<&CancelFn>,
) -> Result<u64> {
    let download_error = |message: String| CluxError::Download {
        url: task.url.clone(),
        message,
    };
    if cancelled(cancel) {
        return Err(cancel_error());
    }

    let response = client
        .get(&task.url)
        .send()
        .await
        .map_err(|err| download_error(err.to_string()))?;
    let status = response.status();
    if !status.is_success() {
        return Err(download_error(format!("HTTP {}", status.as_u16())));
    }

    if let Some(parent) = tmp.parent() {
        tokio::fs::create_dir_all(parent).await.at(parent)?;
    }
    let mut file = tokio::fs::File::create(tmp).await.at(tmp)?;
    let mut hasher = Sha1::new();
    let mut bytes = 0u64;
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        if cancelled(cancel) {
            drop(file);
            let _ = tokio::fs::remove_file(tmp).await;
            return Err(cancel_error());
        }
        let chunk = chunk.map_err(|err| download_error(err.to_string()))?;
        hasher.update(&chunk);
        file.write_all(&chunk).await.at(tmp)?;
        bytes += chunk.len() as u64;
    }
    file.flush().await.at(tmp)?;
    drop(file);

    if let Some(expected) = task.sha1.as_deref() {
        let actual = hex::encode(hasher.finalize());
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(CluxError::ChecksumMismatch {
                path: task.dest.display().to_string(),
                expected: expected.to_string(),
                actual,
            });
        }
    } else if let Some(expected_size) = task.size {
        if bytes != expected_size {
            return Err(download_error(format!(
                "ukuran tidak cocok: diharapkan {expected_size} byte, didapat {bytes}"
            )));
        }
    }
    Ok(bytes)
}

async fn download_one(
    client: &Client,
    task: &DownloadTask,
    cancel: Option<&CancelFn>,
) -> Result<Outcome> {
    if cancelled(cancel) {
        return Err(cancel_error());
    }
    if verify_file(&task.dest, task.sha1.as_deref(), task.size) {
        let bytes = std::fs::metadata(&task.dest)
            .map(|meta| meta.len())
            .unwrap_or_else(|_| task.size.unwrap_or(0));
        return Ok(Outcome {
            kind: OutcomeKind::Skipped,
            bytes,
        });
    }

    if let Some(parent) = task.dest.parent() {
        tokio::fs::create_dir_all(parent).await.at(parent)?;
    }
    let tmp = temp_path(&task.dest);

    let mut last_error: Option<CluxError> = None;
    for attempt in 1..=3u32 {
        if cancelled(cancel) {
            return Err(cancel_error());
        }
        let _ = tokio::fs::remove_file(&tmp).await;
        match try_download(client, task, &tmp, cancel).await {
            Ok(bytes) => {
                if tokio::fs::try_exists(&task.dest).await.unwrap_or(false) {
                    // Windows rename cannot replace an existing file.
                    let _ = tokio::fs::remove_file(&task.dest).await;
                }
                tokio::fs::rename(&tmp, &task.dest).await.at(&task.dest)?;
                return Ok(Outcome {
                    kind: OutcomeKind::Downloaded,
                    bytes,
                });
            }
            Err(error) => {
                let _ = tokio::fs::remove_file(&tmp).await;
                if matches!(error, CluxError::Cancelled) || cancelled(cancel) {
                    return Err(cancel_error());
                }
                last_error = Some(error);
                if attempt < 3 {
                    tokio::time::sleep(Duration::from_millis(250 * u64::from(attempt))).await;
                }
            }
        }
    }

    Err(last_error.unwrap_or_else(|| CluxError::Download {
        url: task.url.clone(),
        message: "unduhan gagal tanpa keterangan".to_string(),
    }))
}

/// Downloads one verified file if needed. Returns `true` when the file was
/// actually downloaded and `false` when a valid local copy was reused.
pub async fn download_verified(
    client: &Client,
    url: &str,
    dest: &Path,
    sha1: Option<&str>,
    size: Option<u64>,
    label: &str,
) -> Result<bool> {
    let task = DownloadTask::new(url, dest, sha1, size, label);
    let outcome = download_one(client, &task, None).await?;
    Ok(outcome.kind == OutcomeKind::Downloaded)
}

/// Downloads all tasks with bounded concurrency, skipping files whose local
/// copy already matches its checksum. Tasks that share a destination are
/// deduplicated.
pub async fn download_all(
    client: &Client,
    tasks: Vec<DownloadTask>,
    concurrency: usize,
    on_progress: ProgressFn,
) -> Result<DownloadSummary> {
    download_all_cancellable(client, tasks, concurrency, on_progress, None).await
}

/// Like [`download_all`], with an optional cooperative cancellation callback.
pub async fn download_all_cancellable(
    client: &Client,
    tasks: Vec<DownloadTask>,
    concurrency: usize,
    on_progress: ProgressFn,
    cancel: Option<CancelFn>,
) -> Result<DownloadSummary> {
    let started = Instant::now();
    if cancelled(cancel.as_ref()) {
        return Err(cancel_error());
    }

    let mut seen = HashSet::new();
    let mut unique = Vec::with_capacity(tasks.len());
    for task in tasks {
        if seen.insert(task.dest.clone()) {
            unique.push(task);
        }
    }

    let total_files = unique.len();
    let total_bytes: u64 = unique.iter().filter_map(|task| task.size).sum();
    let mut state = DownloadProgress {
        total_files,
        total_bytes,
        ..Default::default()
    };
    on_progress(state.clone());

    let concurrency = concurrency.max(1);
    let mut stream = stream::iter(unique.into_iter().map(|task| {
        let client = client.clone();
        let cancel = cancel.clone();
        async move {
            let label = task.label.clone();
            let result = download_one(&client, &task, cancel.as_ref()).await;
            (task, label, result)
        }
    }))
    .buffer_unordered(concurrency);

    let mut errors: Vec<String> = Vec::new();
    let mut bytes_downloaded = 0u64;

    while let Some((task, label, result)) = stream.next().await {
        if cancelled(cancel.as_ref()) {
            return Err(cancel_error());
        }
        state.completed_files += 1;
        match result {
            Ok(outcome) => {
                state.done_bytes += task.size.unwrap_or(outcome.bytes);
                match outcome.kind {
                    OutcomeKind::Downloaded => {
                        state.downloaded_files += 1;
                        bytes_downloaded += outcome.bytes;
                    }
                    OutcomeKind::Skipped => state.skipped_files += 1,
                }
            }
            Err(error) => {
                if matches!(error, CluxError::Cancelled) {
                    return Err(cancel_error());
                }
                state.failed_files += 1;
                errors.push(format!("{label}: {error}"));
            }
        }
        state.current_label = Some(label);
        on_progress(state.clone());
    }

    if cancelled(cancel.as_ref()) {
        return Err(cancel_error());
    }
    if !errors.is_empty() {
        let shown = errors
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join(" | ");
        return Err(CluxError::Download {
            url: format!("{} file", errors.len()),
            message: shown,
        });
    }

    Ok(DownloadSummary {
        total_files,
        downloaded_files: state.downloaded_files,
        skipped_files: state.skipped_files,
        failed_files: 0,
        bytes_downloaded,
        total_bytes,
        duration_ms: started.elapsed().as_millis(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_fraction_prefers_bytes() {
        let progress = DownloadProgress {
            total_files: 10,
            completed_files: 5,
            total_bytes: 1000,
            done_bytes: 250,
            ..Default::default()
        };
        assert!((progress.fraction() - 0.25).abs() < f64::EPSILON);

        let by_files = DownloadProgress {
            total_files: 4,
            completed_files: 3,
            ..Default::default()
        };
        assert!((by_files.fraction() - 0.75).abs() < f64::EPSILON);
    }

    #[test]
    fn verify_detects_wrong_size_and_missing_file() {
        let dir = std::env::temp_dir().join(format!("clux-dl-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("sample.bin");
        std::fs::write(&file, b"hello").unwrap();

        assert!(verify_file(&file, None, Some(5)));
        assert!(!verify_file(&file, None, Some(6)));
        assert!(!verify_file(&dir.join("missing.bin"), None, None));
        // SHA-1 of "hello".
        assert!(verify_file(
            &file,
            Some("aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d"),
            None
        ));
        assert!(!verify_file(
            &file,
            Some("0000000000000000000000000000000000000000"),
            None
        ));

        let _ = std::fs::remove_dir_all(&dir);
    }
}

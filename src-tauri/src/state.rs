//! Shared application state for the Tauri backend.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use clux_core::paths::DataPaths;
use reqwest::Client;
use tauri::AppHandle;

use crate::runtime;

/// Managed by Tauri; cloned into background tasks through the `Arc`.
pub type SharedState = Arc<AppState>;

pub struct AppState {
    pub paths: DataPaths,
    pub runtime_root: Option<PathBuf>,
    pub client: Client,
    /// Versions with an install or launch preparation in flight.
    pub busy: Mutex<HashSet<String>>,
    /// Cancellation flags for in-flight preparations, keyed by version id.
    pub cancels: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// Instances currently starting (between the command call and spawn).
    pub launching: Mutex<HashSet<String>>,
    /// Minecraft processes tracked by instance id.
    pub games: Mutex<HashMap<String, RunningGame>>,
}

#[derive(Clone)]
pub struct RunningGame {
    pub instance_id: String,
    pub version_id: String,
    pub pid: u32,
    pub stopped: Arc<AtomicBool>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl AppState {
    pub fn new(app: &AppHandle) -> Self {
        Self {
            paths: DataPaths::new(runtime::resolve_data_dir(app)),
            runtime_root: runtime::runtime_root_path(app),
            client: clux_core::http_client().expect("membuat HTTP client untuk backend"),
            busy: Mutex::new(HashSet::new()),
            cancels: Mutex::new(HashMap::new()),
            launching: Mutex::new(HashSet::new()),
            games: Mutex::new(HashMap::new()),
        }
    }

    /// Directory that holds the bundled runtimes (`8/`, `17/`, ...), if found.
    pub fn runtime_root(&self) -> Option<&Path> {
        self.runtime_root.as_deref()
    }

    /// Reserves a version for an install/preparation. Fails when it is busy.
    pub fn reserve_version(&self, version_id: &str) -> Result<(), String> {
        let mut busy = lock(&self.busy);
        if !busy.insert(version_id.to_string()) {
            return Err("Versi ini sedang diunduh atau disiapkan.".to_string());
        }
        Ok(())
    }

    pub fn release_version(&self, version_id: &str) {
        lock(&self.busy).remove(version_id);
    }

    /// Creates and registers a fresh cancellation flag for `version_id`.
    pub fn register_cancel(&self, version_id: &str) -> Arc<AtomicBool> {
        let flag = Arc::new(AtomicBool::new(false));
        lock(&self.cancels).insert(version_id.to_string(), flag.clone());
        flag
    }

    pub fn clear_cancel(&self, version_id: &str) {
        lock(&self.cancels).remove(version_id);
    }

    /// Requests cancellation of an in-flight install/preparation, if any.
    pub fn request_cancel(&self, version_id: &str) {
        if let Some(flag) = lock(&self.cancels).get(version_id) {
            flag.store(true, Ordering::SeqCst);
        }
    }

    pub fn begin_launch(&self, instance_id: &str) -> Result<(), String> {
        let mut launching = lock(&self.launching);
        if lock(&self.games).contains_key(instance_id) || !launching.insert(instance_id.to_string())
        {
            return Err("Instance ini sedang berjalan atau disiapkan.".to_string());
        }
        Ok(())
    }

    pub fn end_launch(&self, instance_id: &str) {
        lock(&self.launching).remove(instance_id);
    }

    pub fn is_running(&self, instance_id: &str) -> bool {
        lock(&self.games).contains_key(instance_id)
    }

    pub fn running_game(&self, instance_id: &str) -> Option<RunningGame> {
        lock(&self.games).get(instance_id).cloned()
    }
}

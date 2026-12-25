//! Tauri commands exposed to the frontend. They are thin wrappers around
//! `clux-core` plus event emission for long-running work.

use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use clux_core::account::{Account, AccountProvider, OfflineAccount};
use clux_core::args::LaunchOptions;
use clux_core::download::{CancelFn, DownloadProgress, ProgressFn};
use clux_core::install::{
    InstallHooks, InstallReport, InstallStage, StageFn, ensure_installed_with_hooks,
};
use clux_core::launch::LaunchSpec;
use clux_core::manifest::{load_manifest, resolve_version_id, version_is_installed};
use clux_core::paths::sanitize_id;
use clux_core::rules::RuleContext;
use clux_core::runtime::locate_runtime;
use clux_core::store::{
    InstanceConfig, LauncherConfig, Resolution, delete_instance as remove_instance,
    ensure_instance, is_valid_graphics_backend, list_instances as store_list_instances,
    load_config, load_instance, save_config, save_instance, split_args,
};
use clux_core::version::{VersionManifest, fallback_java_major, supports_graphics_backend};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use tokio::process::Command;

use crate::catalog::{support_for, support_for_id};
use crate::game::{LogSink, pump_reader};
use crate::state::{AppState, RunningGame, SharedState};

// ---------------------------------------------------------------------------
// Payloads
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogVersion {
    pub id: String,
    pub version_type: String,
    pub release_time: Option<String>,
    pub java_major: u32,
    pub support: String,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogResponse {
    pub latest_release: String,
    pub latest_snapshot: String,
    pub versions: Vec<CatalogVersion>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceView {
    pub id: String,
    pub version_id: String,
    pub created_at: u64,
    pub last_played: Option<u64>,
    pub version_installed: bool,
    pub running: bool,
    pub java_major: u32,
    pub support: String,
    pub memory_min_mb: Option<u32>,
    pub memory_max_mb: Option<u32>,
    pub resolution: Option<Resolution>,
    pub graphics_backend: Option<String>,
    pub extra_jvm_args: Vec<String>,
    pub supports_graphics_backend: bool,
    pub game_dir: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceSettingsInput {
    pub memory_min_mb: Option<u32>,
    pub memory_max_mb: Option<u32>,
    pub resolution: Option<Resolution>,
    pub graphics_backend: Option<String>,
    /// Raw text as typed by the user; split into arguments before saving.
    #[serde(default)]
    pub extra_jvm_args: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningGameInfo {
    pub instance_id: String,
    pub version_id: String,
    pub pid: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsInput {
    pub memory_min_mb: u32,
    pub memory_max_mb: u32,
    pub resolution: Option<Resolution>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchStarted {
    pub instance_id: String,
    pub version_id: String,
    pub pid: u32,
    pub username: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceLogs {
    pub launch_log: String,
    pub latest_log: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallStagePayload {
    version_id: String,
    operation: &'static str,
    stage: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallProgressPayload {
    version_id: String,
    operation: &'static str,
    total_files: usize,
    completed_files: usize,
    downloaded_files: usize,
    skipped_files: usize,
    failed_files: usize,
    total_bytes: u64,
    done_bytes: u64,
    fraction: f64,
    current_label: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallSummary {
    pub files_total: usize,
    pub files_downloaded: usize,
    pub files_skipped: usize,
    pub bytes_downloaded: u64,
    pub total_bytes: u64,
    pub java_major: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallFinishedPayload {
    version_id: String,
    operation: &'static str,
    ok: bool,
    error: Option<String>,
    report: Option<InstallSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GameStartedPayload {
    instance_id: String,
    version_id: String,
    pid: u32,
    username: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GameExitPayload {
    instance_id: String,
    version_id: String,
    code: i32,
    stopped: bool,
    crashed: bool,
    summary: Option<String>,
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn instance_view(state: &AppState, config: InstanceConfig) -> InstanceView {
    let game_dir = state.paths.game_dir(&config.id);
    InstanceView {
        version_installed: version_is_installed(&state.paths, &config.version_id),
        running: state.is_running(&config.id),
        java_major: fallback_java_major(&config.version_id),
        support: support_for_id(&config.version_id).to_string(),
        supports_graphics_backend: supports_graphics_backend(&config.version_id),
        game_dir: game_dir.to_string_lossy().into_owned(),
        memory_min_mb: config.memory_min_mb,
        memory_max_mb: config.memory_max_mb,
        resolution: config.resolution,
        graphics_backend: config.graphics_backend,
        extra_jvm_args: config.extra_jvm_args,
        id: config.id,
        version_id: config.version_id,
        created_at: config.created_at,
        last_played: config.last_played,
    }
}

fn notify_instances(app: &AppHandle) {
    let _ = app.emit("instances-changed", ());
}

fn summary_from(report: &InstallReport) -> InstallSummary {
    InstallSummary {
        files_total: report.files_total,
        files_downloaded: report.files_downloaded,
        files_skipped: report.files_skipped,
        bytes_downloaded: report.bytes_downloaded,
        total_bytes: report.total_bytes,
        java_major: report.java_major(),
    }
}

fn validate_instance_name(name: &str) -> Result<(), String> {
    let length = name.chars().count();
    if !(1..=48).contains(&length) {
        return Err("Nama instance harus 1–48 karakter.".to_string());
    }
    if !name
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
    {
        return Err(
            "Nama instance hanya boleh berisi huruf, angka, titik, garis bawah, atau tanda hubung."
                .to_string(),
        );
    }
    if name.chars().all(|ch| ch == '.') {
        return Err("Nama instance tidak valid.".to_string());
    }
    Ok(())
}

fn reveal(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path)
        .map_err(|err| format!("gagal membuat folder {}: {err}", path.display()))?;
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|err| format!("gagal membuka folder: {err}"))
    }
    #[cfg(not(windows))]
    {
        Err("membuka folder hanya didukung di Windows.".to_string())
    }
}

fn read_tail(path: &Path, max_lines: usize, max_bytes: usize) -> String {
    let Ok(bytes) = std::fs::read(path) else {
        return String::new();
    };
    let start = bytes.len().saturating_sub(max_bytes);
    let text = String::from_utf8_lossy(&bytes[start..]).into_owned();
    let mut lines: Vec<&str> = text.lines().collect();
    if lines.len() > max_lines {
        lines = lines.split_off(lines.len() - max_lines);
    }
    lines.join("\n")
}

// ---------------------------------------------------------------------------
// Runtime / app info
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn get_runtime_status(app: AppHandle) -> Vec<crate::runtime::RuntimeInfo> {
    crate::runtime::collect_runtime_status(&app)
}

#[tauri::command]
pub fn get_app_info(app: AppHandle) -> crate::runtime::AppInfo {
    crate::runtime::app_info(&app)
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn get_settings(state: State<'_, SharedState>) -> LauncherConfig {
    load_config(&state.paths)
}

#[tauri::command]
pub fn save_settings(
    state: State<'_, SharedState>,
    settings: SettingsInput,
) -> Result<LauncherConfig, String> {
    if settings.memory_min_mb < 128 || settings.memory_max_mb > 65_536 {
        return Err("RAM harus di antara 128 dan 65536 MB.".to_string());
    }
    if settings.memory_min_mb > settings.memory_max_mb {
        return Err("RAM maksimum harus lebih besar atau sama dengan RAM minimum.".to_string());
    }
    if let Some(resolution) = settings.resolution {
        if !(320..=7680).contains(&resolution.width) || !(240..=4320).contains(&resolution.height) {
            return Err("Resolusi harus di antara 320×240 dan 7680×4320.".to_string());
        }
    }

    let mut config = load_config(&state.paths);
    config.memory_min_mb = settings.memory_min_mb;
    config.memory_max_mb = settings.memory_max_mb;
    config.resolution = settings.resolution;
    let config = config.normalize();
    save_config(&state.paths, &config).map_err(|err| err.to_string())?;
    Ok(config)
}

// ---------------------------------------------------------------------------
// Catalog
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn fetch_versions(
    state: State<'_, SharedState>,
    refresh: Option<bool>,
) -> Result<CatalogResponse, String> {
    let manifest = load_manifest(&state.client, &state.paths, refresh.unwrap_or(false))
        .await
        .map_err(|err| err.to_string())?;

    let versions = manifest
        .versions
        .iter()
        .map(|entry| CatalogVersion {
            id: entry.id.clone(),
            version_type: entry.version_type.clone(),
            release_time: entry.release_time.clone().or_else(|| entry.time.clone()),
            java_major: fallback_java_major(&entry.id),
            support: support_for(entry).to_string(),
            installed: version_is_installed(&state.paths, &entry.id),
        })
        .collect();

    Ok(CatalogResponse {
        latest_release: manifest.latest.release,
        latest_snapshot: manifest.latest.snapshot,
        versions,
    })
}

// ---------------------------------------------------------------------------
// Instances
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_instances(state: State<'_, SharedState>) -> Vec<InstanceView> {
    store_list_instances(&state.paths)
        .into_iter()
        .map(|config| instance_view(&state, config))
        .collect()
}

#[tauri::command]
pub fn get_running_games(state: State<'_, SharedState>) -> Vec<RunningGameInfo> {
    let games = state
        .games
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    games
        .values()
        .map(|game| RunningGameInfo {
            instance_id: game.instance_id.clone(),
            version_id: game.version_id.clone(),
            pid: game.pid,
        })
        .collect()
}

#[tauri::command]
pub fn get_instance(state: State<'_, SharedState>, instance_id: String) -> Option<InstanceView> {
    load_instance(&state.paths, &instance_id).map(|config| instance_view(&state, config))
}

#[tauri::command]
pub async fn create_instance(
    app: AppHandle,
    state: State<'_, SharedState>,
    version_id: String,
    instance_id: Option<String>,
) -> Result<InstanceView, String> {
    let manifest = load_manifest(&state.client, &state.paths, false)
        .await
        .map_err(|err| err.to_string())?;
    let resolved = resolve_version_id(&manifest, &version_id).map_err(|err| err.to_string())?;

    let requested = instance_id
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| resolved.clone());
    validate_instance_name(&requested)?;
    let id = sanitize_id(&requested);
    if id != requested {
        return Err("Nama instance mengandung karakter yang tidak diizinkan.".to_string());
    }

    if let Some(existing) = load_instance(&state.paths, &id) {
        if existing.version_id != resolved {
            return Err(format!(
                "Instance \"{id}\" sudah dipakai untuk versi {}.",
                existing.version_id
            ));
        }
        return Ok(instance_view(&state, existing));
    }

    let config = ensure_instance(&state.paths, &id, &resolved).map_err(|err| err.to_string())?;
    notify_instances(&app);
    Ok(instance_view(&state, config))
}

#[tauri::command]
pub fn update_instance(
    app: AppHandle,
    state: State<'_, SharedState>,
    instance_id: String,
    settings: InstanceSettingsInput,
) -> Result<InstanceView, String> {
    let mut config = load_instance(&state.paths, &instance_id)
        .ok_or_else(|| "Instance tidak ditemukan.".to_string())?;

    if let Some(value) = settings.memory_min_mb {
        if !(128..=65_536).contains(&value) {
            return Err("RAM minimum harus di antara 128 dan 65536 MB.".to_string());
        }
    }
    if let Some(value) = settings.memory_max_mb {
        if !(128..=65_536).contains(&value) {
            return Err("RAM maksimum harus di antara 128 dan 65536 MB.".to_string());
        }
    }
    if let Some(resolution) = settings.resolution {
        if !(320..=7680).contains(&resolution.width) || !(240..=4320).contains(&resolution.height) {
            return Err("Resolusi harus di antara 320×240 dan 7680×4320.".to_string());
        }
    }
    if let Some(backend) = settings.graphics_backend.as_deref() {
        let normalized = backend.trim().to_ascii_lowercase();
        if !normalized.is_empty() && !is_valid_graphics_backend(&normalized) {
            return Err("Renderer harus default, opengl, atau vulkan.".to_string());
        }
        if !supports_graphics_backend(&config.version_id)
            && normalized != "default"
            && !normalized.is_empty()
        {
            return Err("Pilihan renderer hanya tersedia untuk versi 26.2 ke atas.".to_string());
        }
    }

    config.memory_min_mb = settings.memory_min_mb;
    config.memory_max_mb = settings.memory_max_mb;
    config.resolution = settings.resolution;
    config.graphics_backend = settings
        .graphics_backend
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty() && value != "default");
    config.extra_jvm_args = split_args(&settings.extra_jvm_args);
    if config.extra_jvm_args.len() > 64 {
        return Err("Argumen JVM tambahan terlalu banyak (maksimal 64).".to_string());
    }
    let config = config.normalize();
    save_instance(&state.paths, &config).map_err(|err| err.to_string())?;
    notify_instances(&app);
    Ok(instance_view(&state, config))
}

#[tauri::command]
pub fn delete_instance(
    app: AppHandle,
    state: State<'_, SharedState>,
    instance_id: String,
) -> Result<(), String> {
    let id = sanitize_id(&instance_id);
    if state.is_running(&id) {
        return Err("Hentikan Minecraft sebelum menghapus instance.".to_string());
    }
    remove_instance(&state.paths, &id).map_err(|err| err.to_string())?;
    notify_instances(&app);
    Ok(())
}

#[tauri::command]
pub fn open_instance_folder(
    state: State<'_, SharedState>,
    instance_id: String,
) -> Result<(), String> {
    let id = sanitize_id(&instance_id);
    reveal(&state.paths.game_dir(&id))
}

#[tauri::command]
pub fn open_data_folder(state: State<'_, SharedState>) -> Result<(), String> {
    reveal(state.paths.root())
}

#[tauri::command]
pub fn get_instance_logs(state: State<'_, SharedState>, instance_id: String) -> InstanceLogs {
    let id = sanitize_id(&instance_id);
    let launch_log = read_tail(
        &state.paths.instance_logs_dir(&id).join("launch.log"),
        2000,
        256 * 1024,
    );
    let latest_log = read_tail(
        &state.paths.game_dir(&id).join("logs").join("latest.log"),
        2000,
        256 * 1024,
    );
    InstanceLogs {
        launch_log,
        latest_log,
    }
}

// ---------------------------------------------------------------------------
// Install / launch preparation
// ---------------------------------------------------------------------------

async fn run_install(
    app: &AppHandle,
    state: &AppState,
    manifest: &VersionManifest,
    version_id: &str,
    operation: &'static str,
    cancel: Arc<AtomicBool>,
) -> Result<InstallReport, String> {
    let app_for_stage = app.clone();
    let version_for_stage = version_id.to_string();
    let stage: StageFn = Arc::new(move |stage: InstallStage| {
        let _ = app_for_stage.emit(
            "install-stage",
            InstallStagePayload {
                version_id: version_for_stage.clone(),
                operation,
                stage: stage.as_str(),
            },
        );
    });

    let app_for_progress = app.clone();
    let version_for_progress = version_id.to_string();
    let last_emit = Arc::new(Mutex::new(Instant::now() - Duration::from_secs(1)));
    let progress: ProgressFn = Arc::new(move |progress: DownloadProgress| {
        let complete = progress.total_files > 0 && progress.completed_files >= progress.total_files;
        let mut last = last_emit
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !complete && last.elapsed() < Duration::from_millis(90) {
            return;
        }
        *last = Instant::now();
        drop(last);
        let _ = app_for_progress.emit(
            "install-progress",
            InstallProgressPayload {
                version_id: version_for_progress.clone(),
                operation,
                total_files: progress.total_files,
                completed_files: progress.completed_files,
                downloaded_files: progress.downloaded_files,
                skipped_files: progress.skipped_files,
                failed_files: progress.failed_files,
                total_bytes: progress.total_bytes,
                done_bytes: progress.done_bytes,
                fraction: progress.fraction(),
                current_label: progress.current_label.clone(),
            },
        );
    });

    let cancel_flag = cancel.clone();
    let cancel_fn: CancelFn = Arc::new(move || cancel_flag.load(Ordering::Relaxed));
    let hooks = InstallHooks {
        progress: Some(progress),
        stage: Some(stage),
        cancel: Some(cancel_fn),
    };

    let ctx = RuleContext::host();
    ensure_installed_with_hooks(
        &state.client,
        &state.paths,
        manifest,
        version_id,
        &ctx,
        hooks,
    )
    .await
    .map_err(|err| err.to_string())
}

/// Runs an already-reserved preparation, emits its terminal event and always
/// releases the reservation. Callers must have called `reserve_version` and
/// `register_cancel` for `version_id` beforehand.
async fn execute_prepared(
    app: &AppHandle,
    state: &SharedState,
    manifest: &VersionManifest,
    version_id: &str,
    operation: &'static str,
    cancel: Arc<AtomicBool>,
) -> Result<InstallReport, String> {
    let result = run_install(app, state, manifest, version_id, operation, cancel).await;
    state.clear_cancel(version_id);
    state.release_version(version_id);

    let payload = match &result {
        Ok(report) => InstallFinishedPayload {
            version_id: version_id.to_string(),
            operation,
            ok: true,
            error: None,
            report: Some(summary_from(report)),
        },
        Err(error) => InstallFinishedPayload {
            version_id: version_id.to_string(),
            operation,
            ok: false,
            error: Some(error.clone()),
            report: None,
        },
    };
    let _ = app.emit("install-finished", payload);
    result
}

#[tauri::command]
pub async fn install_version(
    app: AppHandle,
    state: State<'_, SharedState>,
    version_id: String,
) -> Result<String, String> {
    let state = state.inner().clone();
    let manifest = load_manifest(&state.client, &state.paths, false)
        .await
        .map_err(|err| err.to_string())?;
    let resolved = resolve_version_id(&manifest, &version_id).map_err(|err| err.to_string())?;

    state.reserve_version(&resolved)?;
    let cancel = state.register_cancel(&resolved);

    let task_state = state.clone();
    let task_version = resolved.clone();
    tauri::async_runtime::spawn(async move {
        let _ = execute_prepared(
            &app,
            &task_state,
            &manifest,
            &task_version,
            "install",
            cancel,
        )
        .await;
    });
    Ok(resolved)
}

#[tauri::command]
pub fn cancel_install(state: State<'_, SharedState>, version_id: String) {
    state.request_cancel(&version_id);
}

// ---------------------------------------------------------------------------
// Launch / stop
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn launch_instance(
    app: AppHandle,
    state: State<'_, SharedState>,
    instance_id: String,
    username: String,
) -> Result<LaunchStarted, String> {
    let state = state.inner().clone();
    let account = OfflineAccount::new(username)
        .and_then(|offline| offline.account())
        .map_err(|err| err.to_string())?;

    let instance = load_instance(&state.paths, &instance_id)
        .ok_or_else(|| "Instance tidak ditemukan.".to_string())?;
    state.begin_launch(&instance.id)?;
    let result = launch_inner(&app, &state, &instance, account).await;
    state.end_launch(&instance.id);
    result
}

async fn launch_inner(
    app: &AppHandle,
    state: &SharedState,
    instance: &InstanceConfig,
    account: Account,
) -> Result<LaunchStarted, String> {
    let manifest = load_manifest(&state.client, &state.paths, false)
        .await
        .map_err(|err| err.to_string())?;
    let version_id =
        resolve_version_id(&manifest, &instance.version_id).map_err(|err| err.to_string())?;

    // Reserve and prepare (downloads anything missing, reuses valid files).
    state.reserve_version(&version_id)?;
    let cancel = state.register_cancel(&version_id);
    let report = execute_prepared(app, state, &manifest, &version_id, "launch", cancel).await?;

    let config = load_config(&state.paths);
    let java_major = config
        .java_major_override
        .unwrap_or_else(|| report.java_major());
    let runtime =
        locate_runtime(java_major, state.runtime_root()).map_err(|err| err.to_string())?;

    let game_dir = state.paths.game_dir(&instance.id);
    let log_file = state
        .paths
        .instance_logs_dir(&instance.id)
        .join("launch.log");
    let memory_min_mb = instance.memory_min_mb.unwrap_or(config.memory_min_mb);
    let memory_max_mb = instance
        .memory_max_mb
        .unwrap_or(config.memory_max_mb)
        .max(memory_min_mb);
    let resolution = instance.resolution.or(config.resolution);
    let mut extra_game_args: Vec<String> = Vec::new();
    if let Some(backend) = instance.graphics_backend.as_deref() {
        if supports_graphics_backend(&version_id) {
            extra_game_args.push("--graphicsBackend".to_string());
            extra_game_args.push(backend.to_string());
        }
    }
    let options = LaunchOptions {
        version_id: version_id.clone(),
        game_dir,
        natives_dir: report.natives_dir.clone(),
        assets_dir: state.paths.assets_dir(),
        asset_index_id: report.asset_index_id.clone(),
        classpath: report.classpath.clone(),
        logging: report.logging(),
        account: account.clone(),
        memory_min_mb,
        memory_max_mb,
        resolution: resolution.map(|resolution| (resolution.width, resolution.height)),
        extra_jvm_args: instance.extra_jvm_args.clone(),
        extra_game_args,
    };
    let spec = LaunchSpec::new(runtime.java_exe.clone(), &report.version, &options);

    let sink = LogSink::create(&log_file, &format!("$ {}\n\n", spec.describe()))
        .await
        .map_err(|err| format!("gagal membuat log peluncuran: {err}"))?;

    let mut command = Command::from(spec.command());
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|err| {
        format!(
            "tidak bisa menjalankan {}: {err}",
            runtime.java_exe.display()
        )
    })?;
    let pid = child
        .id()
        .ok_or_else(|| "PID Minecraft tidak tersedia.".to_string())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "stdout Minecraft tidak tersedia.".to_string())?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "stderr Minecraft tidak tersedia.".to_string())?;

    // Remember the last version/username, and mark the instance as played.
    let mut updated_config = config;
    updated_config.last_version = Some(version_id.clone());
    updated_config.last_username = Some(account.username.clone());
    let mut updated_instance = instance.clone();
    let now = clux_core::store::now_unix();
    updated_instance.last_played = Some(now);
    if let Err(err) = save_config(&state.paths, &updated_config)
        .and_then(|_| save_instance(&state.paths, &updated_instance))
    {
        let _ = child.start_kill();
        return Err(err.to_string());
    }

    let stopped = Arc::new(AtomicBool::new(false));
    {
        let mut games = state
            .games
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        games.insert(
            instance.id.clone(),
            RunningGame {
                instance_id: instance.id.clone(),
                version_id: version_id.clone(),
                pid,
                stopped: stopped.clone(),
            },
        );
    }
    notify_instances(app);

    let sink = Arc::new(tokio::sync::Mutex::new(sink));
    let stdout_task = tauri::async_runtime::spawn(pump_reader(
        stdout,
        sink.clone(),
        app.clone(),
        instance.id.clone(),
    ));
    let stderr_task = tauri::async_runtime::spawn(pump_reader(
        stderr,
        sink.clone(),
        app.clone(),
        instance.id.clone(),
    ));

    // Announce the start before the exit watcher can possibly fire; a game
    // that dies immediately must not emit `game-exit` before `game-started`.
    let _ = app.emit(
        "game-started",
        GameStartedPayload {
            instance_id: instance.id.clone(),
            version_id: version_id.clone(),
            pid,
            username: account.username.clone(),
        },
    );

    let finish_app = app.clone();
    let finish_state = state.clone();
    let finish_instance = instance.id.clone();
    let finish_version = version_id.clone();
    let finish_stopped = stopped.clone();
    tauri::async_runtime::spawn(async move {
        let status = child.wait().await;
        let _ = stdout_task.await;
        let _ = stderr_task.await;

        let code = status.ok().and_then(|status| status.code()).unwrap_or(-1);
        let was_stopped = finish_stopped.load(Ordering::SeqCst);
        let summary = sink.lock().await.crash_summary(code);
        {
            let mut games = finish_state
                .games
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            games.remove(&finish_instance);
        }
        notify_instances(&finish_app);
        let _ = finish_app.emit(
            "game-exit",
            GameExitPayload {
                instance_id: finish_instance,
                version_id: finish_version,
                code,
                stopped: was_stopped,
                crashed: !was_stopped && code != 0,
                summary: if was_stopped { None } else { summary },
            },
        );
    });

    Ok(LaunchStarted {
        instance_id: instance.id.clone(),
        version_id,
        pid,
        username: account.username.clone(),
    })
}

#[tauri::command]
pub async fn stop_instance(
    state: State<'_, SharedState>,
    instance_id: String,
) -> Result<(), String> {
    let game = state
        .running_game(&instance_id)
        .ok_or_else(|| "Instance tidak sedang berjalan.".to_string())?;
    game.stopped.store(true, Ordering::SeqCst);

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let pid = game.pid.to_string();
        let output = Command::new("taskkill")
            .args(["/PID", &pid, "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await
            .map_err(|err| format!("gagal menjalankan taskkill: {err}"))?;
        let _ = output;
    }

    Ok(())
}

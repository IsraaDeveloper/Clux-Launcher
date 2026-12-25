//! `clux` — headless command line for Clux Launcher.
//!
//! ```text
//! clux versions
//! clux install 1.21.11
//! clux launch 1.21.x --offline Clux
//! ```
//!
//! The same `clux-core` engine backs the Tauri app, so anything that works
//! here works there too.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

use clap::{Parser, Subcommand};
use clux_core::account::{AccountProvider, OfflineAccount};
use clux_core::args::LaunchOptions;
use clux_core::download::ProgressFn;
use clux_core::install::ensure_installed;
use clux_core::launch::{LaunchSpec, run_and_wait};
use clux_core::manifest::fetch_manifest;
use clux_core::paths::DataPaths;
use clux_core::rules::RuleContext;
use clux_core::runtime::locate_runtime;
use clux_core::store::{ensure_instance, load_config, now_unix, save_config};
use clux_core::version::VersionManifest;
use clux_core::{CluxError, Result, http_client};

#[derive(Parser, Debug)]
#[command(
    name = "clux",
    version,
    about = "Clux Launcher CLI — pasang dan jalankan Minecraft: Java Edition",
    long_about = None
)]
struct Cli {
    /// Folder data launcher (default: %APPDATA%\CluxLauncher).
    #[arg(long, global = true, env = "CLUX_DATA_DIR")]
    data_dir: Option<PathBuf>,

    /// Folder runtime Java bawaan (berisi 8/, 17/, 21/, 25/).
    #[arg(long, global = true, env = "CLUX_RUNTIMES_DIR")]
    runtimes_dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Tampilkan daftar versi dari manifest Mojang.
    Versions {
        /// Filter tipe: release, snapshot, old_beta, old_alpha, atau all.
        #[arg(long, default_value = "release")]
        kind: String,
        /// Cari berdasarkan potongan id (mis. "1.21" atau "26.4").
        #[arg(long)]
        search: Option<String>,
        /// Jumlah maksimum baris.
        #[arg(long, default_value_t = 25)]
        limit: usize,
    },

    /// Unduh dan verifikasi semua file untuk sebuah versi.
    Install {
        /// Versi: id persis, "latest", "snapshot", atau wildcard seperti 1.21.x.
        version: String,
    },

    /// Pasang (bila perlu) lalu jalankan Minecraft.
    Launch {
        /// Versi: id persis, "latest", "snapshot", atau wildcard seperti 1.21.x.
        version: String,
        /// Nama pemain untuk akun offline.
        #[arg(long, value_name = "NAMA")]
        offline: Option<String>,
        /// Id instance (default: id versi yang di-resolve).
        #[arg(long)]
        instance: Option<String>,
        /// Memori maksimum JVM dalam MB (default dari config, 2048).
        #[arg(long)]
        memory: Option<u32>,
        /// Memori awal JVM dalam MB (default dari config, 512).
        #[arg(long)]
        min_memory: Option<u32>,
        /// Lebar jendela kustom (harus bersama --height).
        #[arg(long, requires = "height")]
        width: Option<u32>,
        /// Tinggi jendela kustom (harus bersama --width).
        #[arg(long, requires = "width")]
        height: Option<u32>,
        /// Jalankan di latar belakang lalu keluar tanpa menunggu game.
        #[arg(long)]
        detach: bool,
        /// Tampilkan perintah Java tanpa menjalankannya.
        #[arg(long)]
        dry_run: bool,
        /// Argumen tambahan untuk Minecraft (setelah --).
        #[arg(last = true, allow_hyphen_values = true)]
        game_args: Vec<String>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("clux: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|err| CluxError::Launch(format!("gagal membuat runtime async: {err}")))?;
    runtime.block_on(run_async(cli))
}

async fn run_async(cli: Cli) -> Result<()> {
    let paths = match &cli.data_dir {
        Some(dir) => DataPaths::new(dir),
        None => DataPaths::from_env(),
    };
    let runtimes_dir = cli.runtimes_dir.clone();

    match cli.command {
        Commands::Versions {
            kind,
            search,
            limit,
        } => cmd_versions(&paths, &kind, search.as_deref(), limit).await,
        Commands::Install { version } => cmd_install(&paths, &version).await,
        Commands::Launch {
            version,
            offline,
            instance,
            memory,
            min_memory,
            width,
            height,
            detach,
            dry_run,
            game_args,
        } => {
            cmd_launch(
                &paths,
                runtimes_dir.as_deref(),
                LaunchRequest {
                    version,
                    offline,
                    instance,
                    memory,
                    min_memory,
                    resolution: width.zip(height),
                    detach,
                    dry_run,
                    game_args,
                },
            )
            .await
        }
    }
}

fn print_versions(manifest: &VersionManifest, kind: &str, search: Option<&str>, limit: usize) {
    let kind_lower = kind.to_ascii_lowercase();
    let needle = search.map(|value| value.to_ascii_lowercase());
    let rows: Vec<_> = manifest
        .versions
        .iter()
        .filter(|entry| kind_lower == "all" || entry.version_type == kind_lower)
        .filter(|entry| {
            needle
                .as_ref()
                .map(|needle| entry.id.to_ascii_lowercase().contains(needle))
                .unwrap_or(true)
        })
        .take(limit)
        .collect();

    println!(
        "Terbaru: release {} | snapshot {}",
        manifest.latest.release, manifest.latest.snapshot
    );
    println!("{:<22} {:<10} {}", "ID", "TIPE", "RILIS");
    for entry in &rows {
        let date = entry
            .release_time
            .as_deref()
            .or(entry.time.as_deref())
            .map(|value| value.get(..10).unwrap_or(value))
            .unwrap_or("-");
        println!("{:<22} {:<10} {}", entry.id, entry.version_type, date);
    }
    let total = manifest
        .versions
        .iter()
        .filter(|entry| kind_lower == "all" || entry.version_type == kind_lower)
        .filter(|entry| {
            needle
                .as_ref()
                .map(|needle| entry.id.to_ascii_lowercase().contains(needle))
                .unwrap_or(true)
        })
        .count();
    println!("Menampilkan {} dari {} versi.", rows.len(), total);
}

async fn cmd_versions(
    paths: &DataPaths,
    kind: &str,
    search: Option<&str>,
    limit: usize,
) -> Result<()> {
    let client = http_client()?;
    let manifest = fetch_manifest(&client, paths).await?;
    print_versions(&manifest, kind, search, limit);
    Ok(())
}

/// Progress printer: one line per ~5% step so the terminal stays readable.
fn progress_printer(label: &'static str) -> ProgressFn {
    let last_bucket = AtomicI32::new(-1);
    Arc::new(move |state| {
        if state.total_files == 0 {
            return;
        }
        let percent = (state.fraction() * 100.0).floor() as i32;
        let bucket = percent / 5;
        let done = state.completed_files == state.total_files;
        let previous = last_bucket.load(Ordering::Relaxed);
        if done || previous == -1 || bucket != previous {
            last_bucket.store(bucket, Ordering::Relaxed);
            let mb = |bytes: u64| bytes as f64 / (1024.0 * 1024.0);
            eprintln!(
                "  {label}: {percent:>3}% ({}/{} file, {:.1}/{:.1} MB)",
                state.completed_files,
                state.total_files,
                mb(state.done_bytes),
                mb(state.total_bytes)
            );
        }
    })
}

fn print_report(report: &clux_core::install::InstallReport) {
    let mb = |bytes: u64| bytes as f64 / (1024.0 * 1024.0);
    println!("Versi        : {} ({})", report.version.id, report.version.version_type);
    println!("Java         : {}", report.java_major());
    println!(
        "File         : {} total, {} diunduh ({:.1} MB), {} dipakai ulang",
        report.files_total,
        report.files_downloaded,
        mb(report.bytes_downloaded),
        report.files_skipped
    );
    println!("Classpath    : {} entri", report.classpath.len());
    println!("Natives      : {}", report.natives_dir.display());
    if let Some(index) = &report.asset_index_file {
        println!("Asset index  : {} ({})", report.asset_index_id, index.display());
    }
    if let Some(jar) = &report.client_jar {
        println!("Client jar   : {}", jar.display());
    }
}

async fn cmd_install(paths: &DataPaths, version: &str) -> Result<()> {
    let client = http_client()?;
    let manifest = fetch_manifest(&client, paths).await?;
    let ctx = RuleContext::host();
    eprintln!("Memasang {version} ...");
    let report = ensure_installed(
        &client,
        paths,
        &manifest,
        version,
        &ctx,
        Some(progress_printer("unduh")),
    )
    .await?;
    print_report(&report);
    println!("Selesai. Jalankan: clux launch {} --offline <nama>", report.version.id);
    Ok(())
}

struct LaunchRequest {
    version: String,
    offline: Option<String>,
    instance: Option<String>,
    memory: Option<u32>,
    min_memory: Option<u32>,
    resolution: Option<(u32, u32)>,
    detach: bool,
    dry_run: bool,
    game_args: Vec<String>,
}

fn save_launch_config(
    paths: &DataPaths,
    version_id: &str,
    username: &str,
    memory_max_mb: Option<u32>,
    memory_min_mb: Option<u32>,
) -> Result<()> {
    let mut config = load_config(paths);
    if let Some(max) = memory_max_mb {
        config.memory_max_mb = max.max(256);
    }
    if let Some(min) = memory_min_mb {
        config.memory_min_mb = min.max(128);
    }
    let config = config.normalize();
    let mut config = config;
    config.last_version = Some(version_id.to_string());
    config.last_username = Some(username.to_string());
    save_config(paths, &config)
}

async fn cmd_launch(
    paths: &DataPaths,
    runtimes_dir: Option<&std::path::Path>,
    request: LaunchRequest,
) -> Result<()> {
    let username = request.offline.clone().ok_or_else(|| {
        CluxError::InvalidInput(
            "login Microsoft belum tersedia; pakai --offline <nama> (3–16 huruf/angka/_)".to_string(),
        )
    })?;
    let account = OfflineAccount::new(username)?.account()?;

    let client = http_client()?;
    let manifest = fetch_manifest(&client, paths).await?;
    let ctx = RuleContext::host();
    eprintln!("Menyiapkan {} ...", request.version);
    let report = ensure_installed(
        &client,
        paths,
        &manifest,
        &request.version,
        &ctx,
        Some(progress_printer("unduh")),
    )
    .await?;
    let version_id = report.version.id.clone();

    let java_major = report.java_major();
    let runtime = locate_runtime(java_major, runtimes_dir)?;

    let instance_id = request
        .instance
        .clone()
        .unwrap_or_else(|| version_id.clone());
    let mut instance = ensure_instance(paths, &instance_id, &version_id)?;
    let game_dir = paths.game_dir(&instance.id);
    std::fs::create_dir_all(&game_dir).map_err(|source| CluxError::Io {
        path: game_dir.clone(),
        source,
    })?;
    let log_file = paths.instance_logs_dir(&instance.id).join("launch.log");

    let config = load_config(paths);
    let memory_max_mb = request.memory.unwrap_or(config.memory_max_mb).max(256);
    let memory_min_mb = request.min_memory.unwrap_or(config.memory_min_mb).max(128);
    let options = LaunchOptions {
        version_id: version_id.clone(),
        game_dir: game_dir.clone(),
        natives_dir: report.natives_dir.clone(),
        assets_dir: paths.assets_dir(),
        asset_index_id: report.asset_index_id.clone(),
        classpath: report.classpath.clone(),
        logging: report.logging(),
        account: account.clone(),
        memory_min_mb,
        memory_max_mb: memory_max_mb.max(memory_min_mb),
        resolution: request.resolution,
        extra_jvm_args: Vec::new(),
        extra_game_args: request.game_args.clone(),
    };
    let spec = LaunchSpec::new(runtime.java_exe.clone(), &report.version, &options);

    println!("Instance     : {}", instance.id);
    println!("Game folder  : {}", game_dir.display());
    println!("Pemain       : {} ({})", account.username, account.dashed_uuid());
    println!(
        "Java         : {} ({})",
        java_major,
        runtime.java_exe.display()
    );
    println!(
        "Memori       : {}–{} MB",
        options.memory_min_mb, options.memory_max_mb
    );
    println!("Log peluncuran: {}", log_file.display());

    if request.dry_run {
        println!("\nPerintah:\n{}", spec.describe());
        return Ok(());
    }

    save_launch_config(
        paths,
        &version_id,
        &account.username,
        request.memory,
        request.min_memory,
    )?;
    instance.last_played = Some(now_unix());
    clux_core::store::save_instance(paths, &instance)?;

    if request.detach {
        let mut command = spec.command();
        command
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        let child = command
            .spawn()
            .map_err(|err| CluxError::Launch(format!("tidak bisa menjalankan Minecraft: {err}")))?;
        println!("Minecraft berjalan di latar belakang (PID {}).", child.id());
        return Ok(());
    }

    println!("\nMenjalankan Minecraft {} ...\n", version_id);
    let code = run_and_wait(&spec, Some(&log_file)).await?;
    if code == 0 {
        println!("\nMinecraft ditutup.");
        Ok(())
    } else {
        Err(CluxError::Launch(format!(
            "Minecraft keluar dengan kode {code}; lihat {}",
            log_file.display()
        )))
    }
}

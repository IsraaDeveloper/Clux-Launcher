//! Core engine for Clux Launcher.
//!
//! This crate is UI-agnostic: it knows how to read Mojang's version manifest,
//! resolve a version for Windows x64, download and verify every file, extract
//! natives and build the Java command line. The Tauri app and the `clux` CLI
//! are thin shells around it.

pub mod account;
pub mod args;
pub mod assets;
pub mod download;
pub mod error;
pub mod install;
pub mod launch;
pub mod manifest;
pub mod paths;
pub mod resolver;
pub mod rules;
pub mod runtime;
pub mod store;
pub mod version;

pub use error::{CluxError, Result};

/// Name reported to Minecraft through `-Dminecraft.launcher.brand`.
pub const LAUNCHER_NAME: &str = "Clux Launcher";
/// Version reported through `-Dminecraft.launcher.version`.
pub const LAUNCHER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Shared HTTP client for Mojang APIs and asset downloads.
pub fn http_client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(format!(
            "CluxLauncher/{} (Windows x64)",
            env!("CARGO_PKG_VERSION")
        ))
        .connect_timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|err| CluxError::Http(format!("gagal membuat HTTP client: {err}")))
}

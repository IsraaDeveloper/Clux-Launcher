use std::path::PathBuf;

use thiserror::Error;

/// All errors that can surface from the launcher core.
#[derive(Debug, Error)]
pub enum CluxError {
    #[error("kesalahan I/O di {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("kesalahan HTTP: {0}")]
    Http(String),

    #[error("JSON tidak valid: {0}")]
    Json(#[from] serde_json::Error),

    #[error("input tidak valid: {0}")]
    InvalidInput(String),

    #[error("versi tidak ditemukan: {0}")]
    VersionNotFound(String),

    #[error("checksum tidak cocok untuk {path}: diharapkan {expected}, didapat {actual}")]
    ChecksumMismatch {
        path: String,
        expected: String,
        actual: String,
    },

    #[error("arsip tidak didukung: {0}")]
    Archive(String),

    #[error("runtime Java {major} tidak ditemukan (dicari di: {searched})")]
    RuntimeNotFound { major: u32, searched: String },

    #[error("unduhan gagal untuk {url}: {message}")]
    Download { url: String, message: String },

    #[error("dihentikan oleh pengguna")]
    Cancelled,

    #[error("gagal menjalankan Minecraft: {0}")]
    Launch(String),
}

pub type Result<T> = std::result::Result<T, CluxError>;

/// Adds the failing path to a `std::io::Error`.
pub trait IoResultExt<T> {
    fn at(self, path: impl Into<PathBuf>) -> Result<T>;
}

impl<T> IoResultExt<T> for std::io::Result<T> {
    fn at(self, path: impl Into<PathBuf>) -> Result<T> {
        let path = path.into();
        self.map_err(|source| CluxError::Io { path, source })
    }
}

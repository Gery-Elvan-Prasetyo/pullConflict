use std::error::Error as _;
use std::io;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Konfigurasi tidak valid: {0}")]
    Config(String),
    #[error("Gagal mengakses database: {0}")]
    Database(#[from] sqlx::Error),
    #[error("Gagal menjalankan migrasi database: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
    #[error("Permintaan HTTP gagal: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Feed tidak valid: {0}")]
    Feed(String),
    #[error("Artikel tidak valid: {0}")]
    Validation(String),
    #[error("Discord gagal: {0}")]
    Discord(#[from] serenity::Error),
    #[error("Kesalahan I/O: {0}")]
    Io(#[from] io::Error),
    #[error("Kesalahan data: {0}")]
    Data(String),
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    /// Include the underlying cause chain, since reqwest's top-level message
    /// ("error sending request for url") hides whether DNS, TCP, TLS, or a
    /// timeout failed.
    pub fn detailed(&self) -> String {
        let mut message = self.to_string();
        let mut cause = self.source();
        while let Some(error) = cause {
            let detail = error.to_string();
            if !message.contains(&detail) {
                message.push_str(": ");
                message.push_str(&detail);
            }
            cause = error.source();
        }
        message
    }
}

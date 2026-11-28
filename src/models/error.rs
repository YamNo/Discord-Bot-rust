use thiserror::Error;

/// Unified error type for the Vexora bot domain and infrastructure.
#[derive(Debug, Error)]
pub enum VexoraError {
    #[error("Saldo tidak cukup: butuh **{needed}** coin, tersedia **{available}** coin.")]
    InsufficientFunds { needed: i64, available: i64 },

    #[error("Cooldown aktif! Coba lagi dalam **{remaining_secs}** detik.")]
    CooldownActive { remaining_secs: i64 },

    #[error("Bukan giliranmu atau kamu bukan peserta aktif dalam sesi ini.")]
    UnauthorizedAction,

    #[error("Permintaan tidak valid: {0}")]
    Validation(String),

    #[error("Data tidak ditemukan: {0}")]
    NotFound(String),

    #[error("Aksi terdeteksi terlalu cepat (anti-spam). Tunggu sebentar.")]
    RateLimited,

    #[error("Sesi game sudah berakhir atau tidak aktif.")]
    SessionEnded,

    #[error("Kesalahan database: {0}")]
    Database(#[from] sqlx::Error),

    #[error("Kesalahan internal: {0}")]
    Internal(String),
}

pub type VexoraResult<T> = Result<T, VexoraError>;

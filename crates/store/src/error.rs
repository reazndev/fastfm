//! The store's error type.

/// Everything that can go wrong in the store.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// SQLite returned an error.
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// The database backup could not be created or verified.
    #[error("database backup failed: {0}")]
    Backup(String),
    /// This database requires a newer build.
    #[error(
        "database schema {applied} exceeds supported schema {latest}. Use a newer FastFM build or restore the pre-upgrade backup."
    )]
    NewerSchema {
        /// Database schema on disk.
        applied: usize,
        /// Highest schema this build can use.
        latest: usize,
    },
    /// A store thread could not be started.
    #[error("could not start a store thread: {0}")]
    Spawn(#[from] std::io::Error),
    /// The store's worker threads have stopped.
    #[error("the store has stopped")]
    Closed,
    /// The row to change does not exist or is not in the required state.
    #[error("not found")]
    NotFound,
    /// Sign-up mode is `closed`.
    #[error("sign-up is closed")]
    SignupClosed,
    /// Another account already uses this name.
    #[error("the name is already taken")]
    NameTaken,
    /// The account is pending or disabled.
    #[error("the account is not active")]
    AccountNotActive,
    /// The change would leave the instance without an active admin.
    #[error("the last active admin cannot be removed")]
    LastAdmin,
    /// A scrobble given to `replace_window` lies outside the window.
    #[error("scrobble at {uts} lies outside the window {from}..{to}")]
    OutsideWindow {
        /// The scrobble's timestamp.
        uts: i64,
        /// Window start, inclusive.
        from: i64,
        /// Window end, exclusive.
        to: i64,
    },
    /// The user changed during a multi-chunk history export.
    #[error("history changed during export, retry the export")]
    HistoryChanged,
    /// A stored value could not be decoded.
    #[error("invalid stored value: {0}")]
    InvalidValue(String),
}

/// Result type of the store.
pub type Result<T, E = StoreError> = std::result::Result<T, E>;

/// Turns "no row was changed" into `NotFound`.
pub(crate) fn changed(rows: usize) -> Result<()> {
    if rows == 0 {
        Err(StoreError::NotFound)
    } else {
        Ok(())
    }
}

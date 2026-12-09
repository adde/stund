//! The one error type of the core.

/// Everything that can go wrong in `stund-core`.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    /// Input that the user can correct. The message is shown as-is in the UI.
    #[error("{0}")]
    Validation(String),
    #[error("{entity} {id} not found")]
    NotFound { entity: &'static str, id: i64 },
    /// A name that already exists.
    #[error("{0}")]
    Conflict(String),
    /// Delete refused because other rows reference the item.
    #[error("{0}")]
    InUse(String),
}

impl Error {
    /// Shorthand for [`Error::Validation`].
    pub(crate) fn validation(message: impl Into<String>) -> Error {
        Error::Validation(message.into())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Errors surfaced by the core. `kind` is stable and safe for the UI to switch on.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("migration error: {0}")]
    Migration(#[from] rusqlite_migration::Error),
    #[error("invalid data: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{0} not found")]
    NotFound(&'static str),
}

impl Error {
    pub fn kind(&self) -> &'static str {
        match self {
            Error::Db(_) | Error::Migration(_) => "storage",
            Error::Json(_) | Error::Invalid(_) => "invalid",
            Error::Conflict(_) => "conflict",
            Error::NotFound(_) => "notFound",
        }
    }

    pub fn invalid(msg: impl Into<String>) -> Self {
        Error::Invalid(msg.into())
    }

    pub fn conflict(msg: impl Into<String>) -> Self {
        Error::Conflict(msg.into())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

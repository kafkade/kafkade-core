use std::fmt;

/// Why the runner refused or failed.
///
/// Messages name the set, step and step name only. They never include SQL results or
/// table contents.
#[derive(Debug)]
#[non_exhaustive]
pub enum StoreError {
    /// The migration set itself is wrong: a mistake in the app.
    InvalidSet { reason: &'static str },
    /// The database is marked as belonging to another migration set.
    AnotherSet,
    /// The database is further along than this app knows, or than the requested step.
    Ahead { found: u32, known: u32 },
    /// The database has schema objects but no set's mark. The app may carry it over with `adopt`.
    UnmarkedNotEmpty,
    /// The database has a version number but no set's mark: something else set it.
    UnmarkedNumbered { found: u32 },
    /// `adopt` can't apply to this database or step.
    NotAdoptable { reason: &'static str },
    /// The connection can't write.
    ReadOnly,
    /// A step failed. The database is as it was after the step before.
    StepFailed {
        set: &'static str,
        step: u32,
        name: &'static str,
        cause: rusqlite::Error,
    },
    /// Reading or writing the database failed outside a step.
    Database(rusqlite::Error),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSet { reason } => write!(f, "invalid migration set: {reason}"),
            Self::AnotherSet => f.write_str("the database belongs to another migration set"),
            Self::Ahead { found, known } => {
                write!(f, "the database is at step {found}, past step {known}")
            }
            Self::UnmarkedNotEmpty => {
                f.write_str("the database isn't empty but belongs to no migration set")
            }
            Self::UnmarkedNumbered { found } => write!(
                f,
                "the database is numbered {found} but belongs to no migration set"
            ),
            Self::NotAdoptable { reason } => write!(f, "can't adopt the database: {reason}"),
            Self::ReadOnly => f.write_str("the database connection is read-only"),
            Self::StepFailed {
                set, step, name, ..
            } => {
                write!(f, "migration set {set}: step {step} ({name}) failed")
            }
            Self::Database(_) => f.write_str("database error"),
        }
    }
}

impl std::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::StepFailed { cause, .. } => Some(cause),
            Self::Database(cause) => Some(cause),
            _ => None,
        }
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Database(e)
    }
}

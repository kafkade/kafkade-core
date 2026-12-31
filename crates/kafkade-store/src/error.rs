use std::fmt;

use crate::outcome::SqliteFailure;

/// One migration step, by its set, number and name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StepId {
    pub set: &'static str,
    pub step: u32,
    pub name: &'static str,
}

/// Why the runner refused or failed.
///
/// Messages name the set, step, step name and SQLite's category and code only. They never include SQL text, results or
/// table contents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum StoreError {
    /// The migration set itself is wrong: a mistake in the app.
    InvalidSet { reason: &'static str },
    /// The database is marked as belonging to another migration set.
    AnotherSet,
    /// The database is further along than this app knows, or than the requested step.
    Ahead { found: u32, known: u32 },
    /// The database has schema objects but no set's mark.
    UnmarkedNotEmpty,
    /// The database has a version number but no set's mark: something else set it.
    UnmarkedNumbered { found: u32 },
    /// The connection can't write.
    ReadOnly,
    /// Another connection held a lock past the lock wait. `at` names the step that couldn't finish, while it ran or
    /// committed; the database is as it was after the step before. `None` while taking the write lock, before any
    /// step started, and in [`progress`](crate::MigrationSet::progress): the database is unchanged.
    Busy { at: Option<StepId> },
    /// A step failed, for a reason other than busy. The database is as it was after the step before.
    StepFailed { at: StepId, cause: SqliteFailure },
    /// Reading or writing the database failed outside a step, for a reason other than busy.
    Database(SqliteFailure),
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
            Self::ReadOnly => f.write_str("the database connection is read-only"),
            Self::Busy { at: None } => f.write_str("the database is busy"),
            Self::Busy {
                at: Some(StepId { set, step, name }),
            } => write!(f, "migration set {set}: step {step} ({name}) is busy"),
            Self::StepFailed {
                at: StepId { set, step, name },
                cause,
            } => write!(
                f,
                "migration set {set}: step {step} ({name}) failed: {cause}"
            ),
            Self::Database(failure) => write!(f, "database error: {failure}"),
        }
    }
}

impl std::error::Error for StoreError {}

/// Whether SQLite reported that another connection holds a lock: busy or locked, with any extended code.
pub(crate) fn busy(e: &rusqlite::Error) -> bool {
    let code = SqliteFailure::of(e).code() & 0xff;
    code == rusqlite::ffi::SQLITE_BUSY || code == rusqlite::ffi::SQLITE_LOCKED
}

/// The runner's error for a SQLite failure outside any step.
pub(crate) fn outside_a_step(e: rusqlite::Error) -> StoreError {
    if busy(&e) {
        StoreError::Busy { at: None }
    } else {
        StoreError::Database(SqliteFailure::of(&e))
    }
}

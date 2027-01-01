//! Removing a library: its library files and leftovers, then its lease's file, then, if asked, its folder (spec 013;
//! vault format, "Removing" and rows L39 to L45).

use std::fmt;
use std::io;

use crate::lease::Lease;

/// Whether [`remove`] also removes the library's folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FolderChoice {
    /// Leave the folder, whatever is in it.
    Keep,
    /// Remove the folder after the lease's file, only if it is then empty (spec 013, D1).
    RemoveIfEmpty,
}

/// What [`remove`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Removed {
    /// Whether any of the library's files was there to remove. `false` is "there was no library".
    pub library: bool,
    /// What happened to the lease's file.
    pub lease_file: LeaseFile,
    /// What happened to the folder.
    pub folder: FolderOutcome,
}

/// What happened to the lease's file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LeaseFile {
    /// Removed, last of the store's names.
    Removed,
    /// Left in place: another process took the lease before it could go (on Windows), or the path no longer named the
    /// file this lease held.
    Kept,
}

/// What happened to the library's folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FolderOutcome {
    /// Removed: nothing else was in it.
    Removed,
    /// Left in place, for this reason, such as [`io::ErrorKind::DirectoryNotEmpty`].
    Kept(io::ErrorKind),
    /// The app asked to keep it.
    NotAsked,
}

/// Why [`remove`] stopped or didn't start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RemoveError {
    /// The lease given is held shared. Nothing changed; the lease was let go.
    NotExclusive,
    /// This name couldn't be removed. Every name before it is gone, nothing after it was touched, and the lease was
    /// let go. Removing again, once the cause is fixed, continues.
    Stopped {
        /// The kind of name.
        at: RemovedName,
        /// Why, as the system reported it. On Windows, a file another process has open is
        /// [`io::ErrorKind::ResourceBusy`].
        cause: io::ErrorKind,
    },
}

/// The kind of name a removal stopped at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RemovedName {
    /// The database.
    Database,
    /// Its write-ahead log.
    Log,
    /// The log's index.
    LogIndex,
    /// Its rollback journal.
    Journal,
    /// The key check.
    KeyCheck,
    /// One of the store's leftovers.
    Leftover,
    /// The lease's file.
    LeaseFile,
}

impl fmt::Display for RemovedName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            RemovedName::Database => "the database",
            RemovedName::Log => "the write-ahead log",
            RemovedName::LogIndex => "the log's index",
            RemovedName::Journal => "the rollback journal",
            RemovedName::KeyCheck => "the key check",
            RemovedName::Leftover => "a leftover",
            RemovedName::LeaseFile => "the lease's file",
        })
    }
}

impl fmt::Display for RemoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RemoveError::NotExclusive => {
                f.write_str("removing a library needs its lease held exclusively")
            }
            RemoveError::Stopped { at, cause } => write!(f, "removing stopped at {at}: {cause}"),
        }
    }
}

impl std::error::Error for RemoveError {}

impl fmt::Display for Removed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.library {
            "library removed"
        } else {
            "no library"
        })?;
        match self.lease_file {
            LeaseFile::Removed => f.write_str(", lease's file removed")?,
            LeaseFile::Kept => f.write_str(", lease's file kept")?,
        }
        match self.folder {
            FolderOutcome::Removed => f.write_str(", folder removed"),
            FolderOutcome::Kept(reason) => write!(f, ", folder kept: {reason}"),
            FolderOutcome::NotAsked => Ok(()),
        }
    }
}

/// Removes the library at the path `lease` holds: the database, its write-ahead log, the log's index and its rollback
/// journal, the key check, the leftovers, then the lease's file, and then, with [`FolderChoice::RemoveIfEmpty`], the
/// folder if nothing else is in it. Never any other name, never through a link, and never a database opened or a key
/// needed.
///
/// `lease` must be held exclusively; the removal takes the library's path from it, and consumes it. Hold it from
/// before the app removes its own files beside the library, after closing every connection to the library.
pub fn remove(lease: Lease, folder: FolderChoice) -> Result<Removed, RemoveError> {
    if !lease.is_exclusive() {
        return Err(RemoveError::NotExclusive);
    }
    let _ = (lease.database(), folder);
    todo!("spec 013, T008")
}

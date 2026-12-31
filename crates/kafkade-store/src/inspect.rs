//! Inspecting a library: what is at its path, read without creating, changing or removing any file (spec 010).

use crate::engine;
use crate::files::{Leftover, LibraryPaths};
use crate::open::{self, Check, Probe};
use crate::outcome::{
    JournalFormat, KeyCheckState, OpenError, Provider, RepairReason, SqliteFailure,
};
use crate::runner;
use crate::{MigrationSet, Standing, StoreError};
use kafkade_crypt::{AppId, DatabaseKey, KeyCheckResult};
use std::fs;
use std::io;
use std::path::Path;

/// Reports what is at `path`, the database's path, without creating, writing, repairing, renaming or removing any
/// file, and without opening the database file except through SQLite, so a connection this process holds keeps its
/// locks.
///
/// Inspect before opening. It relies on the app serializing its launch: nothing else, in any process or connection,
/// writes to the library, checkpoints or recovers it, changes its journal format, or creates or removes its journal
/// files during the call. With a connection to the library open in this process, SQLite may record a read mark in the
/// log's index, which it shares between the process's connections; nothing else changes. A report is a snapshot.
///
/// Refuses unsafe database code before touching any file, as [`create`](crate::create) and [`open`](crate::open) do.
/// Returns [`OpenError::Busy`] when another connection holds the library, [`OpenError::File`] when the folder can't
/// be listed or a name's metadata can't be read, and [`OpenError::Database`] for any other SQLite result. A name that
/// exists is never reported as absent.
pub fn inspect(
    path: &Path,
    key: &DatabaseKey,
    app: &AppId,
    provider: Provider,
) -> Result<Inspection, OpenError> {
    engine::check(provider)?;
    let files = LibraryPaths::of(path)?;
    let present = present_at(&files)?;
    let check = if present.key_check {
        Some(key_check(&files, key, app)?)
    } else {
        None
    };
    let database = if present.database {
        database(&files, key, provider, check.unwrap_or(Check::Missing))?
    } else {
        Database::Absent
    };
    Ok(Inspection {
        present,
        key_check: check.map(open::state),
        database,
    })
}

/// What [`inspect`] found at a library's path.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Inspection {
    /// Which of the library's files and leftovers are there.
    pub present: Present,
    /// The key check's state, as opening reports it. `None` only when nothing has the key check's name; a key check
    /// that isn't a readable file is [`KeyCheckState::NeedsRepair`].
    pub key_check: Option<KeyCheckState>,
    /// The database's state.
    pub database: Database,
}

/// Which of a library's files and leftovers are there, each as anything with that name, a link included.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Present {
    /// The database.
    pub database: bool,
    /// Its rollback journal.
    pub journal: bool,
    /// Its write-ahead log.
    pub log: bool,
    /// The log's index.
    pub log_index: bool,
    /// The key check.
    pub key_check: bool,
    /// A database being created.
    pub creating: bool,
    /// That database's journal.
    pub creating_journal: bool,
    /// A key check being written.
    pub writing_key_check: bool,
}

impl Present {
    /// Any of the database, its journal, its log, the log's index or the key check: a library is here.
    ///
    /// An app that saved a new key before an interrupted creation may reuse that key for the next attempt exactly when
    /// this is `false` in an inspection made after the failed attempt; leftovers don't count. Otherwise it opens or
    /// refuses, and never creates. A failed creation's error alone never decides it.
    pub fn any_library_file(&self) -> bool {
        self.database || self.journal || self.log || self.log_index || self.key_check
    }

    /// Any of this package's leftovers.
    pub fn any_leftover(&self) -> bool {
        self.creating || self.creating_journal || self.writing_key_check
    }
}

/// The state of a library's database.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Database {
    /// Nothing has the database's name.
    Absent,
    /// The database's name is a link, a folder or anything but a regular file. Nothing was read through it.
    NotAFile,
    /// An empty file, or an unencrypted SQLite database.
    NotEncrypted,
    /// The database doesn't open with the key: one of [`OpenError::ProbablyWrongKey`],
    /// [`OpenError::ProbablyDamaged`] or [`OpenError::WrongKeyOrDamaged`], as the format's key check table says.
    DoesntOpen(OpenError),
    /// The database can't be read until it is repaired, which opening does when allowed to.
    NeedsRepair(RepairReason),
    /// The database reads, and this is its header.
    Readable(Header),
}

/// A readable database's header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Header {
    /// `PRAGMA application_id`, as the unsigned number the migration runner writes.
    pub application_id: u32,
    /// `PRAGMA user_version`: the last migration step applied.
    pub user_version: u32,
    /// The journal format the file records.
    pub journal: JournalFormat,
    /// The schema has objects of its own.
    pub has_objects: bool,
}

impl Header {
    /// Where the library stands against `set`, as the migration runner classifies it. `Err` only for an invalid set.
    pub fn standing(&self, set: &MigrationSet) -> Result<Standing, StoreError> {
        runner::standing(
            set,
            self.application_id,
            self.user_version,
            self.has_objects,
        )
    }
}

/// Whether anything has `path`'s name, never following a link. Only "not found" is absence.
fn exists(path: &Path) -> Result<bool, OpenError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// Which of the library's files and leftovers are at `db`'s path, from names only: no key, and no file opened or
/// changed. The same answer [`inspect`] gives in [`Inspection::present`], for a Protected app before it unlocks (spec
/// 012, row L38). A missing folder has nothing present.
pub fn present(db: &Path) -> Result<Present, OpenError> {
    present_at(&LibraryPaths::of(db)?)
}

fn present_at(files: &LibraryPaths) -> Result<Present, OpenError> {
    let mut present = Present {
        database: exists(files.database())?,
        journal: exists(files.journal())?,
        log: exists(files.log())?,
        log_index: exists(files.log_index())?,
        key_check: exists(files.key_check())?,
        ..Present::default()
    };
    let entries = match fs::read_dir(files.folder()) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(present),
        Err(e) => return Err(e.into()),
    };
    for entry in entries {
        match files.leftover(&entry?.file_name()) {
            Some(Leftover::Creating) => present.creating = true,
            Some(Leftover::CreatingJournal) => present.creating_journal = true,
            Some(Leftover::WritingKeyCheck) => present.writing_key_check = true,
            None => {}
        }
    }
    Ok(present)
}

/// The key check, which is there: read only when it is a regular file, and doubtful otherwise, never absent.
fn key_check(files: &LibraryPaths, key: &DatabaseKey, app: &AppId) -> Result<Check, OpenError> {
    if !fs::symlink_metadata(files.key_check())?
        .file_type()
        .is_file()
    {
        return Ok(Check::Found(KeyCheckResult::Unreadable));
    }
    Ok(match open::read_key_check(files, key, app) {
        Check::Missing => Check::Found(KeyCheckResult::Unreadable),
        found => found,
    })
}

/// The database, which is there.
fn database(
    files: &LibraryPaths,
    key: &DatabaseKey,
    provider: Provider,
    check: Check,
) -> Result<Database, OpenError> {
    let found = fs::symlink_metadata(files.database())?;
    if !found.file_type().is_file() {
        return Ok(Database::NotAFile);
    }
    if found.len() == 0 {
        return Ok(Database::NotEncrypted);
    }
    let not_encrypted = |result: Result<(), OpenError>| match result {
        Ok(()) => Ok(false),
        Err(OpenError::NotEncrypted) => Ok(true),
        Err(e) => Err(e),
    };
    match open::read_without_writing(files, key, provider) {
        Ok(read) => {
            let header = runner::read_header_snapshot(&read.conn)
                .map_err(|e| OpenError::Database(SqliteFailure::of(&e)))?;
            read.conn
                .close()
                .map_err(|(_, e)| OpenError::Database(SqliteFailure::of(&e)))?;
            Ok(Database::Readable(Header {
                application_id: header.mark,
                user_version: header.version,
                journal: read.journal,
                has_objects: header.has_objects,
            }))
        }
        Err(Probe::DoesntOpen) => {
            if not_encrypted(open::refuse_unencrypted(files.database()))? {
                Ok(Database::NotEncrypted)
            } else {
                Ok(Database::DoesntOpen(open::doesnt_open(check)))
            }
        }
        Err(Probe::NeedsRepair(reason)) => {
            if not_encrypted(open::refuse_unencrypted(files.database()))? {
                Ok(Database::NotEncrypted)
            } else {
                Ok(Database::NeedsRepair(reason))
            }
        }
        Err(Probe::Failed(e)) => Err(e),
    }
}

/// Constructors for an app's tests, with the `test-support` feature only (spec 012, O12).
#[cfg(feature = "test-support")]
mod test_support {
    use super::{Database, Header, Inspection, Present};
    use crate::outcome::{JournalFormat, KeyCheckState};

    impl Present {
        /// Which of the library's files and leftovers are there, field by field.
        #[allow(clippy::too_many_arguments)]
        pub fn new(
            database: bool,
            journal: bool,
            log: bool,
            log_index: bool,
            key_check: bool,
            creating: bool,
            creating_journal: bool,
            writing_key_check: bool,
        ) -> Present {
            Present {
                database,
                journal,
                log,
                log_index,
                key_check,
                creating,
                creating_journal,
                writing_key_check,
            }
        }
    }

    impl Header {
        /// A readable database's header, field by field.
        pub fn new(
            application_id: u32,
            user_version: u32,
            journal: JournalFormat,
            has_objects: bool,
        ) -> Header {
            Header {
                application_id,
                user_version,
                journal,
                has_objects,
            }
        }
    }

    impl Inspection {
        /// An inspection, field by field.
        pub fn new(
            present: Present,
            key_check: Option<KeyCheckState>,
            database: Database,
        ) -> Inspection {
            Inspection {
                present,
                key_check,
                database,
            }
        }
    }
}

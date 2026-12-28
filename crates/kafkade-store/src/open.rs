//! Opening a library: the engine checks, the read-only check, the key check table, repair, and the writable
//! connection (spec 005; data model "What opening decides"; plan Revision 1).

use crate::engine;
use crate::files::{self, LibraryFiles, ReadMode, Start};
use crate::key;
use crate::outcome::{KeyCheckState, Library, OpenError, Opened, Provider, Repair, code};
use kafkade_crypt::{AppId, DatabaseKey, KeyCheck, KeyCheckResult};
use rusqlite::{Connection, OpenFlags, ffi};
use std::io;
use std::path::Path;
use std::time::Duration;

/// Opens the library at `path`, which is the database file. Never creates anything.
///
/// It refuses unsafe database code before touching any file; checks read-only first, applying the key through
/// SQLCipher's key call and reading page 1; compares the key check; and only then opens for writing. Every result
/// other than [`Opened`] leaves the database, its journal files and its key check as they were. A journal is
/// repaired only when `repair` allows it and the key check matches the key.
///
/// The returned connection has no busy timeout; an app that wants one sets it.
pub fn open(
    path: &Path,
    key: &DatabaseKey,
    app: &AppId,
    provider: Provider,
    repair: Repair,
) -> Result<Opened, OpenError> {
    engine::check(provider)?;
    let files = LibraryFiles::new(path)?;
    match files::read_start(&files.db) {
        Ok(Start::Other) => {}
        Ok(Start::Empty | Start::PlainSqlite) => return Err(OpenError::NotEncrypted),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(OpenError::NotFound),
        Err(e) => return Err(e.into()),
    }
    let check = read_key_check(&files, key, app);

    let mut repaired = false;
    match read_only_check(&files, key, provider) {
        Ok(()) => {}
        Err(Probe::DoesntOpen) => return Err(doesnt_open(check)),
        Err(Probe::NeedsRepair) => {
            if repair == Repair::AllowIfKeyCheckMatches
                && check == Check::Found(KeyCheckResult::Matches)
            {
                repaired = true;
            } else {
                return Err(OpenError::NeedsRepair);
            }
        }
        Err(Probe::Failed(e)) => return Err(e),
    }

    let conn = open_writable(&files.db, key, provider).map_err(|probe| match probe {
        Probe::DoesntOpen => doesnt_open(check),
        Probe::NeedsRepair => OpenError::NeedsRepair,
        Probe::Failed(e) => e,
    })?;
    Ok(Opened {
        library: Library {
            conn,
            db: files.db,
            provider,
        },
        key_check: state(check),
        repaired,
    })
}

/// What the key check beside the database says about `key`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Check {
    Missing,
    Found(KeyCheckResult),
}

pub(crate) fn read_key_check(files: &LibraryFiles, key: &DatabaseKey, app: &AppId) -> Check {
    match std::fs::read(&files.key_check) {
        Ok(bytes) => Check::Found(KeyCheck::compare(&bytes, key, app)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Check::Missing,
        // A key check that can't be read is doubtful, as the format's table treats "unreadable".
        Err(_) => Check::Found(KeyCheckResult::Unreadable),
    }
}

fn state(check: Check) -> KeyCheckState {
    match check {
        Check::Found(KeyCheckResult::Matches) => KeyCheckState::Matches,
        Check::Found(KeyCheckResult::Unsupported) => KeyCheckState::Unsupported,
        Check::Missing | Check::Found(_) => KeyCheckState::NeedsRepair,
    }
}

/// The format's key check table, for a database that doesn't open.
fn doesnt_open(check: Check) -> OpenError {
    match check {
        Check::Found(KeyCheckResult::Matches) => OpenError::ProbablyDamaged,
        Check::Found(KeyCheckResult::DoesntMatch) => OpenError::ProbablyWrongKey,
        Check::Missing | Check::Found(_) => OpenError::WrongKeyOrDamaged,
    }
}

/// Why a check of the database itself didn't pass.
pub(crate) enum Probe {
    /// Page 1 doesn't decrypt with the key.
    DoesntOpen,
    /// SQLite must write before the database can be read.
    NeedsRepair,
    Failed(OpenError),
}

/// Opens read-only in the mode the files present call for, applies the key, checks the provider and reads page 1.
/// Creates and changes nothing: verified in `tests/readonly_probe.rs`.
pub(crate) fn read_only_check(
    files: &LibraryFiles,
    key: &DatabaseKey,
    provider: Provider,
) -> Result<(), Probe> {
    let mode = files::read_mode(files);
    // A log without its index can't be read without writing one. SQLite on Unix takes the lock and then refuses; on
    // Windows it creates the index, even with readonly_shm=1, so the check refuses before SQLite sees the files. A
    // holder in exclusive locking mode keeps its index in memory, so on Windows it reads as needing repair, not busy
    // (plan Revision 2).
    #[cfg(windows)]
    if mode == ReadMode::ReadOnlyShm && !files.shm.exists() {
        return Err(Probe::NeedsRepair);
    }
    let uri = files::read_uri(&files.db, mode).map_err(Probe::Failed)?;
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(uri, flags).map_err(|e| probe(&e, mode))?;
    prove(&conn, key, provider, mode)?;
    conn.close().map_err(|(_, e)| probe(&e, mode))
}

/// Opens for writing, never creating, and proves the key again.
pub(crate) fn open_writable(
    db: &Path,
    key: &DatabaseKey,
    provider: Provider,
) -> Result<Connection, Probe> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(db, flags).map_err(|e| probe(&e, ReadMode::ReadOnly))?;
    prove(&conn, key, provider, ReadMode::ReadOnly)?;
    if conn.is_readonly(rusqlite::MAIN_DB).unwrap_or(true) {
        return Err(Probe::Failed(OpenError::CantWrite));
    }
    Ok(conn)
}

/// Applies the key, checks the provider and reads page 1.
fn prove(
    conn: &Connection,
    key: &DatabaseKey,
    provider: Provider,
    mode: ReadMode,
) -> Result<(), Probe> {
    conn.busy_timeout(Duration::ZERO)
        .map_err(|e| probe(&e, mode))?;
    key::apply(conn, key).map_err(Probe::Failed)?;
    engine::check_provider(conn, provider).map_err(Probe::Failed)?;
    conn.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))
        .map_err(|e| probe(&e, mode))
}

/// What a SQLite error means for opening (research R3 and R4).
fn probe(e: &rusqlite::Error, mode: ReadMode) -> Probe {
    let extended = code(e);
    match extended & 0xff {
        ffi::SQLITE_NOTADB => Probe::DoesntOpen,
        ffi::SQLITE_BUSY | ffi::SQLITE_LOCKED => Probe::Failed(OpenError::Busy),
        _ if matches!(
            extended,
            ffi::SQLITE_READONLY_ROLLBACK
                | ffi::SQLITE_READONLY_RECOVERY
                | ffi::SQLITE_READONLY_CANTINIT
        ) =>
        {
            Probe::NeedsRepair
        }
        // With a log beside the database and its index unusable, a read-only open can't start.
        ffi::SQLITE_CANTOPEN if mode == ReadMode::ReadOnlyShm => Probe::NeedsRepair,
        _ => Probe::Failed(OpenError::Database(extended)),
    }
}

impl Library {
    /// Writes a new key check from `key`, after proving again that `key` opens this library.
    ///
    /// For a library that opened with [`KeyCheckState::NeedsRepair`]. Refused when the key check already matches,
    /// and when it is a newer version than this build knows, which is left alone. The new key check replaces the old
    /// one in one step.
    pub fn repair_key_check(&self, key: &DatabaseKey, app: &AppId) -> Result<(), OpenError> {
        let files = LibraryFiles::new(&self.db)?;
        read_only_check(&files, key, self.provider).map_err(|probe| match probe {
            Probe::DoesntOpen => OpenError::ProbablyWrongKey,
            Probe::NeedsRepair => OpenError::NeedsRepair,
            Probe::Failed(e) => e,
        })?;
        match read_key_check(&files, key, app) {
            Check::Found(KeyCheckResult::Matches) => Err(OpenError::KeyCheckFine),
            Check::Found(KeyCheckResult::Unsupported) => Err(OpenError::KeyCheckNewer),
            Check::Missing
            | Check::Found(KeyCheckResult::DoesntMatch | KeyCheckResult::Unreadable) => {
                let check =
                    KeyCheck::make(key, app).map_err(|_| OpenError::File(io::ErrorKind::Other))?;
                files::write_in_one_step(&files, &files.key_check, &check.to_bytes())
            }
        }
    }
}

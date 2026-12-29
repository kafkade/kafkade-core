//! Opening a library: the engine checks, the read-only check, the key check table, repair, and the writable
//! connection (spec 005; data model "What opening decides"; plan Revision 1).

use crate::engine;
use crate::files::{self, LibraryPaths, ReadMode};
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
/// The returned connection has no busy timeout; an app that wants one sets it. It keeps SQLite's temporary storage in
/// memory, as every connection this package opens does; the app must not change that (spec 009).
pub fn open(
    path: &Path,
    key: &DatabaseKey,
    app: &AppId,
    provider: Provider,
    repair: Repair,
) -> Result<Opened, OpenError> {
    engine::check(provider)?;
    let files = LibraryPaths::of(path)?;
    // Never a handle of our own on the database: closing it would release the locks of every connection this process
    // holds on the file (spec 010, research R11).
    match std::fs::metadata(&files.db) {
        Ok(found) if found.len() == 0 => return Err(OpenError::NotEncrypted),
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(OpenError::NotFound),
        Err(e) => return Err(e.into()),
    }
    let check = read_key_check(&files, key, app);

    let mut repaired = false;
    match read_only_check(&files, key, provider) {
        Ok(()) => {}
        Err(Probe::DoesntOpen) => {
            refuse_unencrypted(&files.db)?;
            return Err(doesnt_open(check));
        }
        Err(Probe::NeedsRepair) => {
            refuse_unencrypted(&files.db)?;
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

    files::test_point("before the writable open");
    let conn = open_writable(&files.db, key, provider).map_err(|probe| match probe {
        Probe::DoesntOpen => doesnt_open(check),
        Probe::NeedsRepair => OpenError::NeedsRepair,
        Probe::Failed(e) => e,
    })?;
    files::test_point("after the writable open");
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

/// Refuses an unencrypted SQLite database as [`OpenError::NotEncrypted`], found by reading it through SQLite without a
/// key. Called when the keyed check didn't read the database, and before any repair, so an unencrypted database is never
/// repaired. Immutable, so it ignores a journal and writes nothing; it passes only when the read says "not a database".
pub(crate) fn refuse_unencrypted(db: &Path) -> Result<(), OpenError> {
    let failed = |e: rusqlite::Error| OpenError::Database(code(&e));
    let uri = files::read_uri(db, ReadMode::Immutable)?;
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(uri, flags).map_err(failed)?;
    engine::keep_temporary_storage_in_memory(&conn)?;
    match conn.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(())) {
        Ok(()) => Err(OpenError::NotEncrypted),
        Err(e) if code(&e) & 0xff == ffi::SQLITE_NOTADB => Ok(()),
        Err(e) => Err(failed(e)),
    }
}

/// What the key check beside the database says about `key`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Check {
    Missing,
    Found(KeyCheckResult),
}

pub(crate) fn read_key_check(files: &LibraryPaths, key: &DatabaseKey, app: &AppId) -> Check {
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
    files: &LibraryPaths,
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
    // Before anything else, so that the read-only check, a repair and the library itself never write temporary files
    // (spec 009). An error here is never read as "doesn't open".
    engine::keep_temporary_storage_in_memory(conn).map_err(Probe::Failed)?;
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
        let files = LibraryPaths::of(&self.db)?;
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

/// Spec 008, C3 and C4: opening with repair, stopped by a real kill before and after the writable open, which rolls
/// a hot journal back. Opening afterwards needs repair or opens with the state before the interrupted write.
#[cfg(all(test, feature = "sqlcipher-tests"))]
mod interrupted {
    use super::*;
    use crate::files::tests::Folder;
    use kafkade_testkit::interrupt::{Interruption, Stop};
    use std::fs;

    const KEY: [u8; 32] = [9; 32];
    const MARKER: &str = "KTKSTOREOPEN0001";

    fn app() -> AppId {
        AppId::new("test-app").unwrap()
    }

    /// A library whose last write was interrupted: its journal is hot, and holds made-up notes with the marker.
    fn library_with_hot_journal(dir: &Path) {
        let work = Folder::new();
        let source = work.0.join("library.db");
        let key = DatabaseKey::from_bytes(&KEY);
        let library = crate::create(&source, &key, &app(), Provider::OpenSsl).unwrap();
        library
            .execute_batch(&format!(
                "CREATE TABLE note (id INTEGER PRIMARY KEY, body TEXT NOT NULL);
                 WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 40)
                 INSERT INTO note (body) SELECT 'made-up note {MARKER} ' || i FROM n;"
            ))
            .unwrap();
        library
            .execute_batch(
                "PRAGMA cache_size = 2; BEGIN;
                 UPDATE note SET body = printf('%.400c', 'x');
                 WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 500)
                 INSERT INTO note (body) SELECT printf('%.400c', 'y') FROM n;",
            )
            .unwrap();
        for name in ["library.db", "library.db-journal", "library.db.kchk"] {
            fs::copy(work.0.join(name), dir.join(name)).unwrap();
        }
        library.execute_batch("ROLLBACK;").unwrap();
        assert!(fs::metadata(dir.join("library.db-journal")).unwrap().len() > 0);
    }

    #[test]
    fn a_killed_repair_needs_repair_or_opens_as_before() {
        Interruption::new()
            .setup(library_with_hot_journal)
            .operation(|dir| {
                let key = DatabaseKey::from_bytes(&KEY);
                let opened = open(
                    &dir.join("library.db"),
                    &key,
                    &app(),
                    Provider::OpenSsl,
                    Repair::AllowIfKeyCheckMatches,
                )
                .unwrap();
                assert!(opened.repaired);
            })
            .check(|dir, stop| {
                let key = DatabaseKey::from_bytes(&KEY);
                let opened = open(
                    &dir.join("library.db"),
                    &key,
                    &app(),
                    Provider::OpenSsl,
                    Repair::Refuse,
                );
                let repaired = *stop != Stop::Point("before the writable open#1".to_owned());
                match opened {
                    Err(OpenError::NeedsRepair) if !repaired => Ok(()),
                    Err(OpenError::NotFound) => Err("not-found"),
                    Err(_) => Err("didnt-open"),
                    Ok(_) if !repaired => Err("opened-before-repair"),
                    Ok(opened) => {
                        let (all, before): (i64, i64) = opened
                            .library
                            .query_row(
                                "SELECT count(*), count(*) FILTER (WHERE body LIKE 'made-up note%') FROM note",
                                [],
                                |r| Ok((r.get(0)?, r.get(1)?)),
                            )
                            .map_err(|_| "cant-read")?;
                        if (all, before) == (40, 40) {
                            Ok(())
                        } else {
                            Err("not-the-state-before")
                        }
                    }
                }
            })
            .marker(MARKER)
            .secret(&KEY)
            .witness("library.db")
            .expect_points(&["before the writable open", "after the writable open"])
            .run(&kafkade_testkit::this_test!());
    }
}

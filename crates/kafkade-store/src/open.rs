//! Opening a library: the engine checks, the read-only check, the key check table, repair, and the writable
//! connection (spec 005; data model "What opening decides"; plan Revision 1).

use crate::engine;
use crate::files::{self, LibraryPaths, ReadMode};
use crate::inspect::Header;
use crate::key;
use crate::outcome::{
    JournalFormat, KeyCheckState, Library, OpenError, Opened, Provider, Repair, RepairReason,
    SqliteFailure, code,
};
use crate::runner;
use kafkade_crypt::{AppId, DatabaseKey, KeyCheck, KeyCheckResult};
use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior, ffi};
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
/// [`Opened::header`] is the header read together with the key's proof, after any repair. For a library whose rollback
/// journal had to be rolled back, the app classifies it and may refuse by dropping the library; the rollback is then the
/// only change, which [`Opened::repaired`] reports (spec 011, rows L29 and L30).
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
        Err(Probe::NeedsRepair(_)) => {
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
    stop_point("after the read-only check")?;

    files::test_point("before the writable open");
    let (conn, header) = open_writable(&files.db, key, provider).map_err(|probe| match probe {
        Probe::DoesntOpen => doesnt_open(check),
        Probe::NeedsRepair(_) => OpenError::NeedsRepair,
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
        header,
    })
}

/// Refuses an unencrypted SQLite database as [`OpenError::NotEncrypted`], found by reading it through SQLite without a
/// key. Called when the keyed check didn't read the database, and before any repair, so an unencrypted database is never
/// repaired. Immutable, so it ignores a journal and writes nothing; it passes only when the read says "not a database".
pub(crate) fn refuse_unencrypted(db: &Path) -> Result<(), OpenError> {
    let failed = |e: rusqlite::Error| OpenError::Database(SqliteFailure::of(&e));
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

pub(crate) fn state(check: Check) -> KeyCheckState {
    match check {
        Check::Found(KeyCheckResult::Matches) => KeyCheckState::Matches,
        Check::Found(KeyCheckResult::Unsupported) => KeyCheckState::Unsupported,
        Check::Missing | Check::Found(_) => KeyCheckState::NeedsRepair,
    }
}

/// The format's key check table, for a database that doesn't open.
pub(crate) fn doesnt_open(check: Check) -> OpenError {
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
    NeedsRepair(RepairReason),
    Failed(OpenError),
}

/// Opens read-only in the mode the files present call for, applies the key, checks the provider and reads page 1.
/// Creates and changes nothing: verified in `tests/readonly_probe.rs`. With neither a journal nor a log, nothing can
/// be in progress, so it reads the database file alone (spec 005); otherwise it reads as inspecting does (spec 010,
/// FR-022).
///
/// It relies on the app serializing launch: nothing else writes to the library, checkpoints or recovers it, changes
/// its journal format, or creates or removes its journal files during the call (spec 010, research R1).
pub(crate) fn read_only_check(
    files: &LibraryPaths,
    key: &DatabaseKey,
    provider: Provider,
) -> Result<(), Probe> {
    let conn = if files::read_mode(files) == ReadMode::Immutable {
        connect(files, ReadMode::Immutable, key, provider)?
    } else {
        read_without_writing(files, key, provider)?.conn
    };
    conn.close()
        .map_err(|(_, e)| probe(&e, ReadMode::Immutable))
}

/// A read-only connection that proved the key, and the journal format the file records.
pub(crate) struct ReadOnly {
    pub(crate) conn: Connection,
    pub(crate) journal: JournalFormat,
}

/// Opens the library read-only without creating, changing or removing any file, in the steps of spec 010's research
/// R1: with a log, `readonly_shm`; otherwise a probe without locks only to tell the formats apart, then a locked read
/// for a rollback-format library, or an immutable one for a write-ahead-log library with no log.
pub(crate) fn read_without_writing(
    files: &LibraryPaths,
    key: &DatabaseKey,
    provider: Provider,
) -> Result<ReadOnly, Probe> {
    if files.wal.exists() {
        // A log without its index can't be read without writing one. SQLite on Unix takes the lock and then refuses;
        // on Windows it creates the index, even with readonly_shm=1, so this refuses before SQLite sees the files. A
        // holder in exclusive locking mode keeps its index in memory, so on Windows it reads as needing repair, not
        // busy (spec 005, plan Revision 2; spec 010, plan Revision 3).
        #[cfg(windows)]
        if !files.shm.exists() {
            return Err(Probe::NeedsRepair(RepairReason::LogIndex));
        }
        let conn = connect(files, ReadMode::ReadOnlyShm, key, provider)?;
        let mode: String = conn
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .map_err(|e| probe(&e, ReadMode::ReadOnlyShm))?;
        let journal = if mode.eq_ignore_ascii_case("wal") {
            JournalFormat::WriteAhead
        } else {
            JournalFormat::Rollback
        };
        return Ok(ReadOnly { conn, journal });
    }
    // Only exactly "can't open" says write-ahead log: SQLite looks for a hot journal before it looks at the format, so
    // a journal to roll back answers first. Every other failure is left to the locked read, or is that error.
    let journal = match connect(files, ReadMode::NoLock, key, provider) {
        Ok(conn) => {
            drop(conn);
            JournalFormat::Rollback
        }
        Err(Probe::Failed(OpenError::Database(f))) if f.code() == ffi::SQLITE_CANTOPEN => {
            JournalFormat::WriteAhead
        }
        Err(Probe::DoesntOpen | Probe::NeedsRepair(RepairReason::RollbackJournal)) => {
            JournalFormat::Rollback
        }
        Err(other) => return Err(other),
    };
    let mode = match journal {
        JournalFormat::Rollback => ReadMode::ReadOnly,
        JournalFormat::WriteAhead => ReadMode::Immutable,
    };
    let conn = connect(files, mode, key, provider)?;
    Ok(ReadOnly { conn, journal })
}

/// Opens the database read-only in `mode` and proves the key.
fn connect(
    files: &LibraryPaths,
    mode: ReadMode,
    key: &DatabaseKey,
    provider: Provider,
) -> Result<Connection, Probe> {
    let uri = files::read_uri(&files.db, mode).map_err(Probe::Failed)?;
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(uri, flags).map_err(|e| probe(&e, mode))?;
    prove(&conn, key, provider, mode)?;
    Ok(conn)
}

/// Opens for writing, never creating, proves the key again, and reads the header.
///
/// The proof and the header are read in one read transaction. SQLite rolls a hot journal back when that transaction
/// takes its shared lock, so the header is the one the rollback restored, and no other connection can write until it
/// ends (spec 011, research R1).
pub(crate) fn open_writable(
    db: &Path,
    key: &DatabaseKey,
    provider: Provider,
) -> Result<(Connection, Header), Probe> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(db, flags).map_err(|e| probe(&e, ReadMode::ReadOnly))?;
    prepare(&conn, key, provider, ReadMode::ReadOnly)?;
    let header = proof_and_header(&conn).map_err(|e| probe(&e, ReadMode::ReadOnly))?;
    if conn.is_readonly(rusqlite::MAIN_DB).unwrap_or(true) {
        return Err(Probe::Failed(OpenError::CantWrite));
    }
    Ok((conn, header))
}

/// Reads page 1 and the header values in one read transaction.
fn proof_and_header(conn: &Connection) -> rusqlite::Result<Header> {
    let tx = Transaction::new_unchecked(conn, TransactionBehavior::Deferred)?;
    tx.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))?;
    let values = runner::read_header(&tx)?;
    let mode: String = tx.query_row("PRAGMA main.journal_mode", [], |row| row.get(0))?;
    tx.finish()?;
    Ok(Header {
        application_id: values.mark,
        user_version: values.version,
        journal: if mode.eq_ignore_ascii_case("wal") {
            JournalFormat::WriteAhead
        } else {
            JournalFormat::Rollback
        },
        has_objects: values.has_objects,
    })
}

/// Applies the key, checks the provider and reads page 1.
fn prove(
    conn: &Connection,
    key: &DatabaseKey,
    provider: Provider,
    mode: ReadMode,
) -> Result<(), Probe> {
    prepare(conn, key, provider, mode)?;
    conn.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))
        .map_err(|e| probe(&e, mode))
}

/// Keeps temporary storage in memory, sets no lock wait, applies the key and checks the provider. Reads nothing.
fn prepare(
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
    engine::check_provider(conn, provider).map_err(Probe::Failed)
}

/// What a SQLite error means for opening (research R3 and R4).
fn probe(e: &rusqlite::Error, mode: ReadMode) -> Probe {
    let extended = code(e);
    match extended & 0xff {
        ffi::SQLITE_NOTADB => Probe::DoesntOpen,
        ffi::SQLITE_BUSY | ffi::SQLITE_LOCKED => Probe::Failed(OpenError::Busy),
        _ if extended == ffi::SQLITE_READONLY_ROLLBACK => {
            Probe::NeedsRepair(RepairReason::RollbackJournal)
        }
        _ if matches!(
            extended,
            ffi::SQLITE_READONLY_RECOVERY | ffi::SQLITE_READONLY_CANTINIT
        ) =>
        {
            Probe::NeedsRepair(RepairReason::LogIndex)
        }
        // With a log beside the database and its index unusable, a read-only open can't start.
        ffi::SQLITE_CANTOPEN if mode == ReadMode::ReadOnlyShm => {
            Probe::NeedsRepair(RepairReason::LogIndex)
        }
        _ => Probe::Failed(OpenError::Database(SqliteFailure::from_code(extended))),
    }
}

/// A failure a test injects at `name`; nothing outside this crate's unit tests.
#[cfg(test)]
fn stop_point(name: &'static str) -> Result<(), OpenError> {
    Ok(crate::files::tests::stop_point(name)?)
}

#[cfg(not(test))]
fn stop_point(_name: &'static str) -> Result<(), OpenError> {
    Ok(())
}

impl Library {
    /// Writes a new key check from `key`, after proving again that `key` opens this library.
    ///
    /// For a library that opened with [`KeyCheckState::NeedsRepair`]. Refused when the key check already matches,
    /// and when it is a newer version than this build knows, which is left alone. The new key check replaces the old
    /// one in one step.
    ///
    /// Classify the library first, with [`Opened::header`]'s standing or [`MigrationSet::progress`](crate::MigrationSet::progress),
    /// and repair only a library the app accepts: a library it then refuses gets no new key check (spec 012, O17).
    pub fn repair_key_check(&self, key: &DatabaseKey, app: &AppId) -> Result<(), OpenError> {
        let files = LibraryPaths::of(&self.db)?;
        read_only_check(&files, key, self.provider).map_err(|probe| match probe {
            Probe::DoesntOpen => OpenError::ProbablyWrongKey,
            Probe::NeedsRepair(_) => OpenError::NeedsRepair,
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
                    .map_err(OpenError::from)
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
        let set = &crate::files::tests::TWO_STEPS;
        let library = crate::create(
            &source,
            &key,
            &app(),
            Provider::OpenSsl,
            set,
            set.last_step(),
        )
        .unwrap();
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
                let repaired = !matches!(
                    stop,
                    Stop::Point(p) if p == "after the read-only check#1" || p == "before the writable open#1"
                );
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
                        if opened.header.user_version != 2 {
                            Err("not-the-restored-header")
                        } else if (all, before) == (40, 40) {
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
            .expect_points(&[
                "after the read-only check",
                "before the writable open",
                "after the writable open",
            ])
            .run(&kafkade_testkit::this_test!());
    }

    /// Spec 011's edge case: a failure after the read-only check, before the writable open, never returns a library,
    /// and leaves the journal to repair.
    #[test]
    fn a_failure_before_the_writable_open_leaves_the_journal_to_repair() {
        let dir = Folder::new();
        library_with_hot_journal(&dir.0);
        let db = dir.0.join("library.db");
        let key = DatabaseKey::from_bytes(&KEY);
        let opened = {
            let _stop = crate::files::tests::stop_at("after the read-only check");
            open(
                &db,
                &key,
                &app(),
                Provider::OpenSsl,
                Repair::AllowIfKeyCheckMatches,
            )
        };
        assert!(opened.is_err());
        let inspected = crate::inspect(&db, &key, &app(), Provider::OpenSsl).unwrap();
        assert_eq!(
            inspected.database,
            crate::Database::NeedsRepair(RepairReason::RollbackJournal)
        );
    }

    /// A write-ahead-log library with a stray journal and no log, with copies of its files in `before/` (spec 010,
    /// row L27).
    fn write_ahead_library_with_stray_journal(dir: &Path, journal: &[u8]) {
        let key = DatabaseKey::from_bytes(&KEY);
        let set = &crate::files::tests::TWO_STEPS;
        let library = crate::create(
            &dir.join("library.db"),
            &key,
            &app(),
            Provider::OpenSsl,
            set,
            set.last_step(),
        )
        .unwrap();
        let mode: String = library
            .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
        library
            .execute_batch(&format!(
                "CREATE TABLE note (id INTEGER PRIMARY KEY, body TEXT NOT NULL);
                 INSERT INTO note (body) VALUES ('made-up note {MARKER}');"
            ))
            .unwrap();
        library.into_connection().close().unwrap();
        fs::write(dir.join("library.db-journal"), journal).unwrap();
        let before = dir.join("before");
        fs::create_dir(&before).unwrap();
        for name in ["library.db", "library.db-journal", "library.db.kchk"] {
            fs::copy(dir.join(name), before.join(name)).unwrap();
        }
    }

    /// Every file of the library is as `write_ahead_library_with_stray_journal` left it, and there are no others.
    fn unchanged(dir: &Path) -> Result<(), &'static str> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .map_err(|_| "cant-list")?
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n != "before" && n != "tmp")
            .collect();
        names.sort();
        if names != ["library.db", "library.db-journal", "library.db.kchk"] {
            return Err("files-added-or-removed");
        }
        for name in &names {
            let now = fs::read(dir.join(name)).map_err(|_| "cant-read")?;
            let then = fs::read(dir.join("before").join(name)).map_err(|_| "cant-read")?;
            if now != then {
                return Err("a-file-changed");
            }
        }
        Ok(())
    }

    /// L27: opening a write-ahead-log library with a stray `journal`, stopped by a real kill after its read-only
    /// check, finds every file as it was; run to the end, it opens. One `Interruption` per test (spec 008).
    fn a_stray_journal_is_read_without_writing(journal: &'static [u8], test: &str) {
        Interruption::new()
            .setup(move |dir| write_ahead_library_with_stray_journal(dir, journal))
            .operation(|dir| {
                let key = DatabaseKey::from_bytes(&KEY);
                open(
                    &dir.join("library.db"),
                    &key,
                    &app(),
                    Provider::OpenSsl,
                    Repair::Refuse,
                )
                .unwrap();
            })
            .check(|dir, stop| match stop {
                Stop::Point(p)
                    if p == "after the read-only check#1" || p == "before the writable open#1" =>
                {
                    unchanged(dir)
                }
                _ => Ok(()),
            })
            .marker(MARKER)
            .secret(&KEY)
            .expect_points(&["after the read-only check", "before the writable open"])
            .run(test);
    }

    #[test]
    fn an_empty_stray_journal_beside_a_write_ahead_library_is_read_without_writing() {
        a_stray_journal_is_read_without_writing(b"", &kafkade_testkit::this_test!());
    }

    #[test]
    fn a_zeroed_stray_journal_beside_a_write_ahead_library_is_read_without_writing() {
        a_stray_journal_is_read_without_writing(&[0; 512], &kafkade_testkit::this_test!());
    }

    /// L27: a failure injected right after the read-only check leaves every file as it was.
    #[test]
    fn a_refusal_after_the_read_only_check_leaves_a_stray_journal_library_unchanged() {
        for journal in [&b""[..], &[0u8; 512][..]] {
            let folder = Folder::new();
            write_ahead_library_with_stray_journal(&folder.0, journal);
            let key = DatabaseKey::from_bytes(&KEY);
            {
                let _stop = crate::files::tests::stop_at("after the read-only check");
                let opened = open(
                    &folder.0.join("library.db"),
                    &key,
                    &app(),
                    Provider::OpenSsl,
                    Repair::Refuse,
                );
                assert_eq!(opened.unwrap_err(), OpenError::File(io::ErrorKind::Other));
            }
            assert_eq!(unchanged(&folder.0), Ok(()));
        }
    }
}

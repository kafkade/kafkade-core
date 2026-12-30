#![cfg(feature = "sqlcipher-tests")]
//! What SQLite and SQLCipher do, pinned down before the opening code relies on it (spec 005, T006 and T007; research
//! R3 and R6). If one of these fails after an update, the opening code's assumptions need checking again.

mod common;
use common::*;
use kafkade_crypt::DatabaseKey;
use rusqlite::{Connection, OpenFlags};
use std::fs;
use std::path::Path;

#[derive(Clone, Copy)]
enum Mode {
    /// `SQLITE_OPEN_READ_ONLY` alone.
    ReadOnly,
    /// The same, with `readonly_shm=1`.
    ReadOnlyShm,
    /// The same, with `immutable=1`.
    Immutable,
}

/// Opens read-only in `mode`, applies the key, counts the notes and closes. Returns the count or the extended code.
fn read(db: &Path, key: &DatabaseKey, mode: Mode) -> Result<i64, i32> {
    let query = match mode {
        Mode::ReadOnly => "",
        Mode::ReadOnlyShm => "?readonly_shm=1",
        Mode::Immutable => "?immutable=1",
    };
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let code = |e: rusqlite::Error| match e {
        rusqlite::Error::SqliteFailure(f, _) => f.extended_code,
        other => panic!("unexpected error: {other}"),
    };
    let conn = Connection::open_with_flags(format!("file:{}{query}", db.display()), flags)
        .map_err(code)?;
    let hex: String = key.expose().iter().map(|b| format!("{b:02x}")).collect();
    conn.execute_batch(&format!("PRAGMA key = \"x'{hex}'\";"))
        .map_err(code)?;
    conn.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))
        .map_err(code)?;
    let notes = conn
        .query_row("SELECT count(*) FROM note", [], |row| row.get(0))
        .map_err(code)?;
    conn.close().map_err(|(_, e)| code(e))?;
    Ok(notes)
}

/// A write-ahead-log library whose last note is only in the log, copied as if the app stopped: no `-shm`.
fn wal_with_frames(dir: &TempDir, with_zeroed_shm: bool) {
    let work = TempDir::new();
    library(&work.db(), &key(1), Journal::WriteAhead);
    let writer = keyed(&work.db(), &key(1));
    writer
        .execute_batch(
            "PRAGMA wal_autocheckpoint = 0; INSERT INTO note (body) VALUES ('only in the log');",
        )
        .expect("write to the log");
    fs::copy(work.db(), dir.db()).expect("copy the database");
    fs::copy(beside(&work.db(), "-wal"), beside(&dir.db(), "-wal")).expect("copy the log");
    if with_zeroed_shm {
        fs::write(beside(&dir.db(), "-shm"), vec![0u8; 32 * 1024]).expect("write an index");
    }
}

const CANTOPEN: i32 = rusqlite::ffi::SQLITE_CANTOPEN;
const NOTADB: i32 = rusqlite::ffi::SQLITE_NOTADB;
const READONLY_ROLLBACK: i32 = rusqlite::ffi::SQLITE_READONLY_ROLLBACK;

#[test]
fn a_clean_write_ahead_log_library_leaves_side_files_unless_immutable() {
    let plain = TempDir::new();
    library(&plain.db(), &key(1), Journal::WriteAhead);
    assert_eq!(read(&plain.db(), &key(1), Mode::ReadOnly), Ok(10));
    assert_eq!(
        snapshot(plain.path()).names(),
        ["library.db", "library.db-shm", "library.db-wal"]
    );

    let shm = TempDir::new();
    library(&shm.db(), &key(1), Journal::WriteAhead);
    if cfg!(windows) {
        // SQLite's Windows code creates a missing index even with readonly_shm=1 (plan Revision 2).
        assert_eq!(read(&shm.db(), &key(1), Mode::ReadOnlyShm), Ok(10));
        assert!(snapshot(shm.path()).names().contains(&"library.db-shm"));
    } else {
        assert_eq!(read(&shm.db(), &key(1), Mode::ReadOnlyShm), Err(CANTOPEN));
        assert_eq!(
            snapshot(shm.path()).names(),
            ["library.db", "library.db-wal"]
        );
    }

    let immutable = TempDir::new();
    library(&immutable.db(), &key(1), Journal::WriteAhead);
    let before = snapshot(immutable.path());
    assert_eq!(read(&immutable.db(), &key(1), Mode::Immutable), Ok(10));
    assert_eq!(snapshot(immutable.path()), before);
}

#[test]
fn a_clean_rollback_journal_library_reads_without_any_change() {
    let dir = TempDir::new();
    library(&dir.db(), &key(1), Journal::Rollback);
    let before = snapshot(dir.path());
    assert_eq!(read(&dir.db(), &key(1), Mode::ReadOnly), Ok(10));
    assert_eq!(read(&dir.db(), &key(1), Mode::Immutable), Ok(10));
    assert_eq!(snapshot(dir.path()), before);
}

#[test]
fn a_hot_journal_is_refused_read_only_but_immutable_reads_past_it() {
    let dir = TempDir::new();
    library_with_hot_journal(&dir.db(), &key(1));
    let before = snapshot(dir.path());
    assert_eq!(
        read(&dir.db(), &key(1), Mode::ReadOnly),
        Err(READONLY_ROLLBACK)
    );
    assert_eq!(
        read(&dir.db(), &key(1), Mode::ReadOnlyShm),
        Err(READONLY_ROLLBACK)
    );
    // immutable=1 ignores the journal: it must never be used when a journal is there.
    assert!(read(&dir.db(), &key(1), Mode::Immutable).is_ok());
    assert_eq!(snapshot(dir.path()), before);
}

#[test]
fn a_log_without_its_index_needs_writing_unless_read_only_creates_one() {
    let shm = TempDir::new();
    wal_with_frames(&shm, false);
    let before = snapshot(shm.path());
    if cfg!(windows) {
        // Windows creates the index and reads the log, so the opening code refuses before SQLite sees the files.
        assert_eq!(read(&shm.db(), &key(1), Mode::ReadOnlyShm), Ok(11));
        assert!(snapshot(shm.path()).names().contains(&"library.db-shm"));
    } else {
        assert_eq!(read(&shm.db(), &key(1), Mode::ReadOnlyShm), Err(CANTOPEN));
        assert_eq!(snapshot(shm.path()), before);
    }

    let plain = TempDir::new();
    wal_with_frames(&plain, false);
    assert_eq!(read(&plain.db(), &key(1), Mode::ReadOnly), Ok(11));
    assert!(snapshot(plain.path()).names().contains(&"library.db-shm"));

    // immutable=1 ignores the log: it must never be used when a log is there.
    let immutable = TempDir::new();
    wal_with_frames(&immutable, false);
    assert_eq!(read(&immutable.db(), &key(1), Mode::Immutable), Ok(10));
}

#[test]
fn a_log_with_a_usable_index_reads_with_readonly_shm_without_any_change() {
    let dir = TempDir::new();
    wal_with_frames(&dir, true);
    let before = snapshot(dir.path());
    assert_eq!(read(&dir.db(), &key(1), Mode::ReadOnlyShm), Ok(11));
    assert_eq!(snapshot(dir.path()), before);
}

#[test]
fn a_wrong_key_is_not_a_database_and_changes_nothing() {
    for (journal, mode) in [
        (Journal::Rollback, Mode::ReadOnly),
        (Journal::WriteAhead, Mode::Immutable),
    ] {
        let dir = TempDir::new();
        library(&dir.db(), &key(1), journal);
        let before = snapshot(dir.path());
        assert_eq!(read(&dir.db(), &key(2), mode), Err(NOTADB));
        assert_eq!(snapshot(dir.path()), before);
    }
}

#[test]
fn vacuum_writes_page_one_of_an_empty_library_and_nothing_else() {
    let dir = TempDir::new();
    let conn = keyed(&dir.db(), &key(1));
    assert_eq!(fs::metadata(dir.db()).map(|m| m.len()).unwrap_or(0), 0);
    conn.execute_batch("VACUUM;").expect("vacuum");
    conn.close().expect("close");
    assert_eq!(fs::metadata(dir.db()).expect("the file").len(), 4096);

    let mut reopened = keyed(&dir.db(), &key(1));
    let header: (i64, i64, i64) = reopened
        .query_row(
            "SELECT (SELECT user_version FROM pragma_user_version),
                    (SELECT application_id FROM pragma_application_id),
                    (SELECT count(*) FROM sqlite_schema)",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("read the header");
    assert_eq!(header, (0, 0, 0));
    assert!(
        keyed(&dir.db(), &key(2))
            .query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))
            .is_err()
    );

    static STEPS: &[kafkade_store::Migration] = &[kafkade_store::Migration {
        step: 1,
        name: "notes",
        sql: "CREATE TABLE note (id INTEGER PRIMARY KEY);",
    }];
    static SET: kafkade_store::MigrationSet =
        kafkade_store::MigrationSet::new("probe-notes", STEPS);
    SET.migrate(&mut reopened)
        .expect("the runner sees an empty, unmarked database");
}

// Spec 010, research R1, R2 and R11: what inspecting and opening rely on to read without writing.

const BUSY: i32 = rusqlite::ffi::SQLITE_BUSY;

/// Opens read-only with `query` and a zero busy timeout, applies `key` if given, reads the schema and returns the
/// journal mode the connection reports, or the extended code.
fn look(db: &Path, key: Option<&DatabaseKey>, query: &str) -> Result<String, i32> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let code = |e: rusqlite::Error| match e {
        rusqlite::Error::SqliteFailure(f, _) => f.extended_code,
        other => panic!("unexpected error: {other}"),
    };
    let conn = Connection::open_with_flags(format!("file:{}{query}", db.display()), flags)
        .map_err(code)?;
    conn.busy_timeout(std::time::Duration::ZERO).map_err(code)?;
    conn.execute_batch("PRAGMA temp_store = MEMORY;")
        .map_err(code)?;
    if let Some(key) = key {
        let hex: String = key.expose().iter().map(|b| format!("{b:02x}")).collect();
        conn.execute_batch(&format!("PRAGMA key = \"x'{hex}'\";"))
            .map_err(code)?;
    }
    conn.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))
        .map_err(code)?;
    let mode = conn
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .map_err(code)?;
    conn.close().map_err(|(_, e)| code(e))?;
    Ok(mode)
}

const NOLOCK: &str = "?mode=ro&nolock=1";
const LOCKED: &str = "?mode=ro";
const IMMUTABLE: &str = "?mode=ro&immutable=1";
const READONLY_SHM: &str = "?mode=ro&readonly_shm=1";

/// A folder holding `library.db` in `journal` format, with `extra` files beside it.
fn library_with(journal: Journal, extra: &[(&str, &[u8])]) -> TempDir {
    let dir = TempDir::new();
    library(&dir.db(), &key(1), journal);
    for (suffix, bytes) in extra {
        fs::write(beside(&dir.db(), suffix), bytes).expect("write a side file");
    }
    dir
}

const ZEROS: [u8; 512] = [0; 512];

#[test]
fn nolock_tells_the_journal_formats_apart_and_changes_nothing() {
    let rollback: [&[(&str, &[u8])]; 3] = [&[], &[("-journal", b"")], &[("-journal", &ZEROS)]];
    for extra in rollback {
        let dir = library_with(Journal::Rollback, extra);
        let before = snapshot(dir.path());
        assert_eq!(
            look(&dir.db(), Some(&key(1)), NOLOCK),
            Ok("delete".to_owned())
        );
        assert_eq!(snapshot(dir.path()), before);
    }
    let zeroed_index = [0u8; 32 * 1024];
    let write_ahead: [&[(&str, &[u8])]; 4] = [
        &[],
        &[("-shm", &zeroed_index)],
        &[("-journal", b"")],
        &[("-journal", &ZEROS)],
    ];
    for extra in write_ahead {
        let dir = library_with(Journal::WriteAhead, extra);
        let before = snapshot(dir.path());
        assert_eq!(look(&dir.db(), Some(&key(1)), NOLOCK), Err(CANTOPEN));
        assert_eq!(snapshot(dir.path()), before);
    }
}

#[test]
fn plain_read_only_creates_side_files_for_a_write_ahead_library_with_a_stray_journal() {
    let dir = library_with(Journal::WriteAhead, &[("-journal", b"")]);
    assert_eq!(look(&dir.db(), Some(&key(1)), LOCKED), Ok("wal".to_owned()));
    let after = snapshot(dir.path());
    assert!(
        after.names().contains(&"library.db-wal"),
        "{:?}",
        after.names()
    );
}

#[test]
fn a_hot_journal_beside_a_write_ahead_library_is_found_before_its_format() {
    let hot = TempDir::new();
    library_with_hot_journal(&hot.db(), &key(1));
    let journal = fs::read(beside(&hot.db(), "-journal")).expect("read the hot journal");
    let dir = library_with(Journal::WriteAhead, &[("-journal", &journal)]);
    let before = snapshot(dir.path());
    assert_eq!(
        look(&dir.db(), Some(&key(1)), NOLOCK),
        Err(READONLY_ROLLBACK)
    );
    assert_eq!(
        look(&dir.db(), Some(&key(1)), LOCKED),
        Err(READONLY_ROLLBACK)
    );
    assert_eq!(snapshot(dir.path()), before);
}

#[test]
fn an_immutable_connection_reports_delete_for_a_write_ahead_library() {
    let dir = library_with(Journal::WriteAhead, &[]);
    assert_eq!(
        look(&dir.db(), Some(&key(1)), IMMUTABLE),
        Ok("delete".to_owned())
    );
}

#[test]
fn an_empty_stray_log_reads_in_rollback_format_and_needs_repair_in_write_ahead_format() {
    let dir = library_with(Journal::Rollback, &[("-wal", b"")]);
    let before = snapshot(dir.path());
    assert_eq!(
        look(&dir.db(), Some(&key(1)), READONLY_SHM),
        Ok("delete".to_owned())
    );
    assert_eq!(snapshot(dir.path()), before);

    let dir = library_with(Journal::WriteAhead, &[("-wal", b"")]);
    let before = snapshot(dir.path());
    if cfg!(windows) {
        // SQLite's Windows code creates the missing index and reads the empty log, as for a log with frames
        // (`a_log_without_its_index_needs_writing_unless_read_only_creates_one`); opening and inspecting refuse a log
        // without its index on Windows before SQLite sees the files.
        assert_eq!(
            look(&dir.db(), Some(&key(1)), READONLY_SHM),
            Ok("wal".to_owned())
        );
        assert!(snapshot(dir.path()).names().contains(&"library.db-shm"));
    } else {
        assert_eq!(look(&dir.db(), Some(&key(1)), READONLY_SHM), Err(CANTOPEN));
        assert_eq!(snapshot(dir.path()), before);
    }
}

#[test]
fn a_keyless_read_tells_an_unencrypted_database_from_anything_else() {
    for query in [IMMUTABLE, NOLOCK] {
        let plain = TempDir::new();
        plain_database(&plain.db());
        let before = snapshot(plain.path());
        assert!(look(&plain.db(), None, query).is_ok(), "{query}");
        assert_eq!(snapshot(plain.path()), before);

        for journal in [Journal::Rollback, Journal::WriteAhead] {
            let dir = library_with(journal, &[]);
            let before = snapshot(dir.path());
            assert_eq!(look(&dir.db(), None, query), Err(NOTADB), "{query}");
            assert_eq!(snapshot(dir.path()), before);
        }

        let other = TempDir::new();
        fs::write(other.db(), [7u8; 4096]).expect("write other bytes");
        let before = snapshot(other.path());
        assert_eq!(look(&other.db(), None, query), Err(NOTADB), "{query}");
        assert_eq!(snapshot(other.path()), before);
    }
}

#[test]
fn nolock_reads_past_a_write_in_another_process_where_a_locked_read_is_busy() {
    let dir = library_with(Journal::Rollback, &[]);
    hold_in_another_process(&dir.db(), Held::RollbackWrite, || {
        let before = snapshot(dir.path());
        assert!(before.names().contains(&"library.db-journal"));
        assert!(look(&dir.db(), Some(&key(1)), NOLOCK).is_ok());
        assert_eq!(look(&dir.db(), Some(&key(1)), LOCKED), Err(BUSY));
        assert_eq!(snapshot(dir.path()), before);
    });
}

#[test]
fn readonly_shm_reads_a_log_another_process_holds_without_any_change() {
    let dir = library_with(Journal::WriteAhead, &[]);
    hold_in_another_process(&dir.db(), Held::LogWrite, || {
        let before = snapshot(dir.path());
        assert_eq!(
            look(&dir.db(), Some(&key(1)), READONLY_SHM),
            Ok("wal".to_owned())
        );
        assert_eq!(snapshot(dir.path()), before);
    });
}

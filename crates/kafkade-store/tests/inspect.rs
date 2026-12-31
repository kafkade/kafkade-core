#![cfg(feature = "sqlcipher-tests")]
//! Spec 010, rows L21 and L22: inspecting reports exactly what is at a library's path, and changes nothing. Every
//! state here is built from made-up data, with no connection to the library open in this process unless the test says
//! so, and compared file by file before and after.

mod common;
use common::*;
use kafkade_crypt::DatabaseKey;
use kafkade_store::{
    CREATING, Database, Inspection, JournalFormat, KeyCheckState, Migration, MigrationSet,
    OpenError, Present, Provider, RepairReason, Standing, WRITING_KEY_CHECK,
};
use std::fs;
use std::path::Path;

/// The provider this repository's SQLCipher test build uses.
const PROVIDER: Provider = Provider::OpenSsl;

fn inspect_with(db: &Path, key: &DatabaseKey) -> Result<Inspection, OpenError> {
    kafkade_store::inspect(db, key, &app(), PROVIDER)
}

/// Inspects with `key(1)`, and checks that no file in the folder changed.
fn inspected(dir: &TempDir) -> Inspection {
    let before = snapshot(dir.path());
    let inspection = inspect_with(&dir.db(), &key(1)).expect("inspects");
    assert_eq!(
        snapshot(dir.path()),
        before,
        "inspecting changed the folder"
    );
    // Spec 012, row L38: without the key, the same answer, and nothing opened or changed.
    let keyless = kafkade_store::present(&dir.db()).expect("reads names");
    assert_eq!(keyless, inspection.present, "the keyless report differs");
    assert_eq!(
        snapshot(dir.path()),
        before,
        "the keyless report changed the folder"
    );
    inspection
}

/// What is present, by the names of `Present`'s fields.
fn present(names: &[&str]) -> Present {
    let mut present = Present::default();
    for name in names {
        match *name {
            "database" => present.database = true,
            "journal" => present.journal = true,
            "log" => present.log = true,
            "log_index" => present.log_index = true,
            "key_check" => present.key_check = true,
            "creating" => present.creating = true,
            "creating_journal" => present.creating_journal = true,
            "writing_key_check" => present.writing_key_check = true,
            other => panic!("no such file: {other}"),
        }
    }
    present
}

const SUFFIX: &str = "0123456789abcdef";

fn creating() -> String {
    format!("library.db{CREATING}{SUFFIX}")
}

fn creating_journal() -> String {
    format!("library.db{CREATING}{SUFFIX}-journal")
}

fn writing_key_check() -> String {
    format!("library.db{WRITING_KEY_CHECK}{SUFFIX}")
}

/// The header of a readable library, as `(application_id, user_version, journal format, has objects)`.
fn header(inspection: &Inspection) -> (u32, u32, JournalFormat, bool) {
    match inspection.database {
        Database::Readable(header) => (
            header.application_id,
            header.user_version,
            header.journal,
            header.has_objects,
        ),
        other => panic!("not readable: {other:?}"),
    }
}

/// The test helpers' library: ten made-up notes, no set's mark.
const NOTES: (u32, u32) = (0, 0);

#[test]
fn an_empty_folder_holds_nothing() {
    let dir = TempDir::new();
    let inspection = inspected(&dir);
    assert_eq!(inspection.present, Present::default());
    assert!(!inspection.present.any_library_file());
    assert!(!inspection.present.any_leftover());
    assert_eq!(inspection.key_check, None);
    assert_eq!(inspection.database, Database::Absent);
}

#[test]
fn leftovers_alone_are_reported_and_are_no_library() {
    for (name, field) in [
        (creating(), "creating"),
        (creating_journal(), "creating_journal"),
        (writing_key_check(), "writing_key_check"),
    ] {
        let dir = TempDir::new();
        fs::write(dir.path().join(&name), b"made-up").unwrap();
        let inspection = inspected(&dir);
        assert_eq!(inspection.present, present(&[field]), "{name}");
        assert!(!inspection.present.any_library_file());
        assert!(inspection.present.any_leftover());
        assert_eq!(inspection.database, Database::Absent);
    }

    // A folder with a leftover's name is still reported, never read or removed.
    let dir = TempDir::new();
    fs::create_dir(dir.path().join(creating())).unwrap();
    assert_eq!(inspected(&dir).present, present(&["creating"]));

    // A name that only looks like a leftover isn't one.
    let dir = TempDir::new();
    fs::write(dir.path().join("library.db.creating-archive"), b"made-up").unwrap();
    assert_eq!(inspected(&dir).present, Present::default());
}

#[test]
fn a_rollback_library_reads_clean_and_beside_a_stray_journal_or_log() {
    let dir = TempDir::new();
    library_with_check(&dir.db(), &key(1), &app(), Journal::Rollback);
    let inspection = inspected(&dir);
    assert_eq!(inspection.present, present(&["database", "key_check"]));
    assert!(inspection.present.any_library_file());
    assert_eq!(inspection.key_check, Some(KeyCheckState::Matches));
    assert_eq!(
        header(&inspection),
        (NOTES.0, NOTES.1, JournalFormat::Rollback, true)
    );

    for journal in [&b""[..], &[0u8; 512][..]] {
        fs::write(beside(&dir.db(), "-journal"), journal).unwrap();
        let inspection = inspected(&dir);
        assert_eq!(
            inspection.present,
            present(&["database", "journal", "key_check"])
        );
        assert_eq!(header(&inspection).2, JournalFormat::Rollback);
    }
    fs::remove_file(beside(&dir.db(), "-journal")).unwrap();

    // An empty stray log: read on Unix; on Windows a log without its index is refused before SQLite sees it.
    fs::write(beside(&dir.db(), "-wal"), b"").unwrap();
    let inspection = inspected(&dir);
    assert_eq!(
        inspection.present,
        present(&["database", "log", "key_check"])
    );
    if cfg!(windows) {
        assert_eq!(
            inspection.database,
            Database::NeedsRepair(RepairReason::LogIndex)
        );
    } else {
        assert_eq!(header(&inspection).2, JournalFormat::Rollback);
    }
}

/// A write-ahead-log library whose last note is only in the log, with the log and a usable index copied beside it.
fn write_ahead_with_log_and_index(dir: &TempDir) {
    let work = TempDir::new();
    library_with_check(&work.db(), &key(1), &app(), Journal::WriteAhead);
    let writer = keyed(&work.db(), &key(1));
    writer
        .execute_batch(
            "PRAGMA wal_autocheckpoint = 0; INSERT INTO note (body) VALUES ('only in the log');",
        )
        .unwrap();
    for suffix in ["", "-wal", "-shm", ".kchk"] {
        fs::copy(beside(&work.db(), suffix), beside(&dir.db(), suffix)).unwrap();
    }
}

#[test]
fn a_write_ahead_library_reads_with_and_without_its_log_and_index() {
    let dir = TempDir::new();
    write_ahead_with_log_and_index(&dir);
    let inspection = inspected(&dir);
    assert_eq!(
        inspection.present,
        present(&["database", "log", "log_index", "key_check"])
    );
    assert_eq!(header(&inspection).2, JournalFormat::WriteAhead);

    // An index of zeros is read, not repaired.
    fs::write(beside(&dir.db(), "-shm"), [0u8; 32 * 1024]).unwrap();
    assert_eq!(header(&inspected(&dir)).2, JournalFormat::WriteAhead);

    let dir = TempDir::new();
    library_with_check(&dir.db(), &key(1), &app(), Journal::WriteAhead);
    let inspection = inspected(&dir);
    assert_eq!(inspection.present, present(&["database", "key_check"]));
    assert_eq!(
        header(&inspection),
        (NOTES.0, NOTES.1, JournalFormat::WriteAhead, true)
    );

    fs::write(beside(&dir.db(), "-shm"), [0u8; 32 * 1024]).unwrap();
    let inspection = inspected(&dir);
    assert_eq!(
        inspection.present,
        present(&["database", "log_index", "key_check"])
    );
    assert_eq!(header(&inspection).2, JournalFormat::WriteAhead);
    fs::remove_file(beside(&dir.db(), "-shm")).unwrap();

    for journal in [&b""[..], &[0u8; 512][..]] {
        fs::write(beside(&dir.db(), "-journal"), journal).unwrap();
        let inspection = inspected(&dir);
        assert_eq!(
            inspection.present,
            present(&["database", "journal", "key_check"])
        );
        assert_eq!(header(&inspection).2, JournalFormat::WriteAhead);
    }
}

#[test]
fn leftovers_beside_a_library_are_reported_with_it() {
    for (name, field) in [
        (creating(), "creating"),
        (creating_journal(), "creating_journal"),
        (writing_key_check(), "writing_key_check"),
    ] {
        let dir = TempDir::new();
        library_with_check(&dir.db(), &key(1), &app(), Journal::Rollback);
        fs::write(dir.path().join(&name), b"made-up").unwrap();
        let inspection = inspected(&dir);
        assert_eq!(
            inspection.present,
            present(&["database", "key_check", field]),
            "{name}"
        );
        assert_eq!(header(&inspection).2, JournalFormat::Rollback);
    }

    // A creation stopped between linking and removing its temporary name leaves a second name for the database.
    let dir = TempDir::new();
    library_with_check(&dir.db(), &key(1), &app(), Journal::Rollback);
    fs::hard_link(dir.db(), dir.path().join(creating())).unwrap();
    let inspection = inspected(&dir);
    assert_eq!(
        inspection.present,
        present(&["database", "key_check", "creating"])
    );
    assert_eq!(header(&inspection).2, JournalFormat::Rollback);
}

#[test]
fn the_key_check_is_reported_as_opening_reports_it_and_never_as_absent_when_it_is_there() {
    let library = || {
        let dir = TempDir::new();
        library(&dir.db(), &key(1), Journal::Rollback);
        dir
    };
    let check = |dir: &TempDir| beside(&dir.db(), ".kchk");

    let dir = library();
    assert_eq!(inspected(&dir).key_check, None);

    write_key_check(&dir.db(), &key(1), &app());
    assert_eq!(inspected(&dir).key_check, Some(KeyCheckState::Matches));

    write_key_check(&dir.db(), &key(2), &app());
    assert_eq!(inspected(&dir).key_check, Some(KeyCheckState::NeedsRepair));

    write_key_check(&dir.db(), &key(1), &app());
    let mut bytes = fs::read(check(&dir)).unwrap();
    bytes.truncate(10);
    fs::write(check(&dir), &bytes).unwrap();
    assert_eq!(inspected(&dir).key_check, Some(KeyCheckState::NeedsRepair));

    write_key_check(&dir.db(), &key(1), &app());
    let mut bytes = fs::read(check(&dir)).unwrap();
    bytes[4] = 1;
    fs::write(check(&dir), &bytes).unwrap();
    assert_eq!(inspected(&dir).key_check, Some(KeyCheckState::Unsupported));

    let dir = library();
    fs::create_dir(check(&dir)).unwrap();
    let inspection = inspected(&dir);
    assert!(inspection.present.key_check);
    assert_eq!(inspection.key_check, Some(KeyCheckState::NeedsRepair));

    #[cfg(unix)]
    {
        let dir = library();
        std::os::unix::fs::symlink(dir.path().join("nowhere"), check(&dir)).unwrap();
        let inspection = inspected(&dir);
        assert!(inspection.present.key_check);
        assert_eq!(inspection.key_check, Some(KeyCheckState::NeedsRepair));
    }
}

#[test]
fn a_database_that_is_not_a_file_is_reported_and_never_read() {
    let dir = TempDir::new();
    fs::create_dir(dir.db()).unwrap();
    let inspection = inspected(&dir);
    assert_eq!(inspection.present, present(&["database"]));
    assert_eq!(inspection.database, Database::NotAFile);

    #[cfg(unix)]
    {
        let elsewhere = TempDir::new();
        library(&elsewhere.db(), &key(1), Journal::Rollback);
        let dir = TempDir::new();
        std::os::unix::fs::symlink(elsewhere.db(), dir.db()).unwrap();
        let before = snapshot(elsewhere.path());
        let inspection = inspected(&dir);
        assert_eq!(inspection.database, Database::NotAFile);
        assert_eq!(snapshot(elsewhere.path()), before);
    }
}

#[test]
fn an_empty_file_or_an_unencrypted_database_is_not_encrypted() {
    let dir = TempDir::new();
    fs::write(dir.db(), b"").unwrap();
    assert_eq!(inspected(&dir).database, Database::NotEncrypted);

    let dir = TempDir::new();
    plain_database(&dir.db());
    assert_eq!(inspected(&dir).database, Database::NotEncrypted);
}

#[test]
fn a_database_that_doesnt_open_gives_the_key_check_table_s_answer() {
    let unchanged = |dir: &TempDir, key: &DatabaseKey| {
        let before = snapshot(dir.path());
        let inspection = inspect_with(&dir.db(), key).expect("inspects");
        assert_eq!(snapshot(dir.path()), before);
        inspection
    };

    let dir = TempDir::new();
    library_with_check(&dir.db(), &key(1), &app(), Journal::Rollback);
    let inspection = unchanged(&dir, &key(2));
    assert_eq!(inspection.key_check, Some(KeyCheckState::NeedsRepair));
    assert_eq!(
        inspection.database,
        Database::DoesntOpen(OpenError::ProbablyWrongKey)
    );

    flip_bit(&dir.db(), 1000);
    assert_eq!(
        unchanged(&dir, &key(1)).database,
        Database::DoesntOpen(OpenError::ProbablyDamaged)
    );

    let dir = TempDir::new();
    library(&dir.db(), &key(1), Journal::Rollback);
    assert_eq!(
        unchanged(&dir, &key(2)).database,
        Database::DoesntOpen(OpenError::WrongKeyOrDamaged)
    );
}

static TWO: &[Migration] = &[
    Migration {
        step: 1,
        name: "widgets",
        sql: "CREATE TABLE widget (id INTEGER PRIMARY KEY);",
    },
    Migration {
        step: 2,
        name: "gadgets",
        sql: "CREATE TABLE gadget (id INTEGER PRIMARY KEY);",
    },
];
static SET: MigrationSet = MigrationSet::new("test-widgets", TWO);

static THREE: &[Migration] = &[
    TWO[0],
    TWO[1],
    Migration {
        step: 3,
        name: "gizmos",
        sql: "CREATE TABLE gizmo (id INTEGER PRIMARY KEY);",
    },
];
static NEWER: MigrationSet = MigrationSet::new("test-widgets", THREE);
static OTHER: MigrationSet = MigrationSet::new("test-other", TWO);

/// The standing against `SET` of an empty encrypted library migrated by `set` to `step`, if any.
fn standing_after(migrated: Option<(&MigrationSet, u32)>) -> Standing {
    let dir = TempDir::new();
    let mut conn = keyed(&dir.db(), &key(1));
    conn.execute_batch("VACUUM;").unwrap();
    if let Some((set, step)) = migrated {
        set.migrate_to(&mut conn, step).unwrap();
    }
    conn.close().unwrap();
    match inspected(&dir).database {
        Database::Readable(header) => header.standing(&SET).unwrap(),
        other => panic!("not readable: {other:?}"),
    }
}

#[test]
fn a_library_s_standing_against_a_set_follows_the_runner() {
    assert_eq!(standing_after(None), Standing::NotStarted);
    assert_eq!(
        standing_after(Some((&SET, 1))),
        Standing::PartWay { step: 1, last: 2 }
    );
    assert_eq!(
        standing_after(Some((&SET, 2))),
        Standing::Complete { step: 2 }
    );
    assert_eq!(
        standing_after(Some((&NEWER, 3))),
        Standing::Newer { found: 3, known: 2 }
    );
    assert_eq!(standing_after(Some((&OTHER, 1))), Standing::AnotherSet);

    let dir = TempDir::new();
    library(&dir.db(), &key(1), Journal::Rollback);
    match inspected(&dir).database {
        Database::Readable(header) => {
            assert_eq!(header.standing(&SET).unwrap(), Standing::UnmarkedNotEmpty)
        }
        other => panic!("not readable: {other:?}"),
    }
}

#[test]
fn l22_a_journal_to_roll_back_or_a_log_without_its_index_needs_repair() {
    let dir = TempDir::new();
    library_with_hot_journal(&dir.db(), &key(1));
    assert_eq!(
        inspected(&dir).database,
        Database::NeedsRepair(RepairReason::RollbackJournal)
    );

    let hot = fs::read(beside(&dir.db(), "-journal")).unwrap();
    let dir = TempDir::new();
    library(&dir.db(), &key(1), Journal::WriteAhead);
    fs::write(beside(&dir.db(), "-journal"), &hot).unwrap();
    assert_eq!(
        inspected(&dir).database,
        Database::NeedsRepair(RepairReason::RollbackJournal)
    );

    let dir = TempDir::new();
    library_with_log_to_recover(&dir.db(), &key(1));
    assert_eq!(
        inspected(&dir).database,
        Database::NeedsRepair(RepairReason::LogIndex)
    );

    let dir = TempDir::new();
    library(&dir.db(), &key(1), Journal::WriteAhead);
    fs::write(beside(&dir.db(), "-wal"), b"").unwrap();
    assert_eq!(
        inspected(&dir).database,
        Database::NeedsRepair(RepairReason::LogIndex)
    );
}

#[test]
fn a_library_another_process_holds_is_busy_and_unchanged() {
    for journal in [Journal::Rollback, Journal::WriteAhead] {
        let dir = TempDir::new();
        library_with_check(&dir.db(), &key(1), &app(), journal);
        hold_in_another_process(&dir.db(), Held::Exclusive, || {
            let before = snapshot(dir.path());
            let result = inspect_with(&dir.db(), &key(1));
            assert_eq!(snapshot(dir.path()), before, "{journal:?}");
            // As row L15's test: on Windows a holder in exclusive mode leaves a log without its index.
            if cfg!(windows) && journal == Journal::WriteAhead {
                assert_eq!(
                    result.expect("inspects").database,
                    Database::NeedsRepair(RepairReason::LogIndex)
                );
            } else {
                assert_eq!(result.unwrap_err(), OpenError::Busy, "{journal:?}");
            }
        });
    }
}

/// Research R4: with a connection to the library open in this process, the database, the log and the key check don't
/// change; SQLite may record a read mark in the log's index, which it shares between the process's connections.
#[test]
fn a_connection_in_this_process_leaves_the_database_log_and_key_check_unchanged() {
    let dir = TempDir::new();
    library_with_check(&dir.db(), &key(1), &app(), Journal::WriteAhead);
    let writer = keyed(&dir.db(), &key(1));
    writer
        .execute_batch(
            "PRAGMA wal_autocheckpoint = 0; INSERT INTO note (body) VALUES ('only in the log');",
        )
        .unwrap();
    let before = snapshot(dir.path());
    let inspection = inspect_with(&dir.db(), &key(1)).expect("inspects");
    assert_eq!(header(&inspection).2, JournalFormat::WriteAhead);
    let after = snapshot(dir.path());
    for name in ["library.db", "library.db-wal", "library.db.kchk"] {
        assert_eq!(after.entry(name), before.entry(name), "{name}");
    }
    drop(writer);
}

/// Spec 010, D2 and FR-017: a saved key may be reused for a new creation exactly when a fresh inspection finds none
/// of the library's files; leftovers don't count. Whenever one is there, creating is refused and changes nothing.
#[test]
fn key_reuse_follows_the_library_files_present() {
    static SET: MigrationSet = MigrationSet::new("test-reuse", TWO);
    type Build = fn(&TempDir);
    let states: [(&str, Build); 16] = [
        ("empty", |_| {}),
        ("a creation leftover", |d| {
            fs::write(d.path().join(creating()), b"x").unwrap()
        }),
        ("its journal", |d| {
            fs::write(d.path().join(creating_journal()), b"x").unwrap()
        }),
        ("a key check being written", |d| {
            fs::write(d.path().join(writing_key_check()), b"x").unwrap()
        }),
        ("every kind of leftover", |d| {
            for name in [creating(), creating_journal(), writing_key_check()] {
                fs::write(d.path().join(name), b"x").unwrap();
            }
        }),
        ("a name that only looks like a leftover", |d| {
            fs::write(d.path().join("library.db.creating-archive"), b"x").unwrap()
        }),
        ("a library", |d| {
            library_with_check(&d.db(), &key(1), &app(), Journal::Rollback)
        }),
        ("a library with a leftover", |d| {
            library_with_check(&d.db(), &key(1), &app(), Journal::Rollback);
            fs::write(d.path().join(creating()), b"x").unwrap();
        }),
        ("a database alone", |d| {
            library(&d.db(), &key(1), Journal::Rollback)
        }),
        ("an empty database file", |d| {
            fs::write(d.db(), b"").unwrap()
        }),
        ("an unencrypted database", |d| plain_database(&d.db())),
        ("a folder at the database's name", |d| {
            fs::create_dir(d.db()).unwrap()
        }),
        ("a journal alone", |d| {
            fs::write(beside(&d.db(), "-journal"), b"x").unwrap()
        }),
        ("a log alone", |d| {
            fs::write(beside(&d.db(), "-wal"), b"").unwrap()
        }),
        ("an index alone", |d| {
            fs::write(beside(&d.db(), "-shm"), b"").unwrap()
        }),
        ("a key check alone", |d| {
            write_key_check(&d.db(), &key(1), &app())
        }),
    ];
    for (state, build) in states {
        let dir = TempDir::new();
        build(&dir);
        let reusable = !inspected(&dir).present.any_library_file();
        let expected = matches!(
            state,
            "empty"
                | "a creation leftover"
                | "its journal"
                | "a key check being written"
                | "every kind of leftover"
                | "a name that only looks like a leftover"
        );
        assert_eq!(reusable, expected, "{state}");
        let before = snapshot(dir.path());
        let created = kafkade_store::create(&dir.db(), &key(1), &app(), PROVIDER, &SET, 2);
        if reusable {
            created.unwrap_or_else(|e| panic!("{state}: {e:?}"));
        } else {
            let err = created.expect_err(state);
            assert!(
                matches!(
                    err,
                    kafkade_store::CreateError::NotCreated(OpenError::AlreadyExists)
                ),
                "{state}: {err:?}"
            );
            assert_eq!(snapshot(dir.path()), before, "{state}");
        }
    }
}

/// Spec 011, row L35: the lease's file is neither a library file nor a leftover.
#[test]
fn l35_the_lease_s_file_changes_nothing_inspecting_reports() {
    let dir = TempDir::new();
    library_with_check(&dir.db(), &key(1), &app(), Journal::Rollback);
    let without = inspected(&dir);
    let lease = kafkade_store::Lease::exclusive(&dir.db(), std::time::Duration::ZERO).unwrap();
    assert_eq!(inspected(&dir), without, "beside a library, held");
    drop(lease);
    assert_eq!(inspected(&dir), without, "beside a library, not held");

    let alone = TempDir::new();
    let empty = inspected(&alone);
    let _lease = kafkade_store::Lease::shared(&alone.db(), std::time::Duration::ZERO).unwrap();
    assert_eq!(inspected(&alone), empty, "alone");
    assert!(!inspected(&alone).present.any_library_file());
    assert!(!inspected(&alone).present.any_leftover());
    let paths = kafkade_store::LibraryPaths::new(&alone.db()).unwrap();
    assert_eq!(
        paths.leftover(std::ffi::OsStr::new("library.db.lease")),
        None
    );
}

/// Spec 012, row L38: a missing folder gives the same keyless answer as inspecting it.
#[test]
fn l38_a_missing_folder_reports_nothing_present_without_the_key() {
    let dir = TempDir::new();
    let db = dir.path().join("missing").join("library.db");
    let inspected = inspect_with(&db, &key(1)).expect("inspects");
    assert_eq!(kafkade_store::present(&db).unwrap(), inspected.present);
    assert!(!dir.path().join("missing").exists());
}

#![cfg(feature = "sqlcipher-tests")]
//! One test for each row of the vault format's "Local library" refusal rows. Each builds its case from made-up data,
//! checks the exact result, and compares every file before and after unless the row changes files.
//!
//! - L1 is tested in `plain_build.rs`: it needs a build without SQLCipher.
//! - L2 is tested by `engine.rs`'s unit tests: this build's SQLCipher is the minimum, and an older one can't be linked.
//! - L19 and L20 are tested by `engine.rs`'s unit tests too: this build's SQLCipher keeps temporary storage in memory,
//!   and one that can't would have to be built again (spec 009, research R6).

mod common;
use common::*;
use kafkade_crypt::{AppId, DatabaseKey};
use kafkade_store::{
    CreateError, Database, JournalFormat, KeyCheckState, Migration, MigrationSet, OpenError,
    Opened, Provider, Repair, RepairReason, Standing, UnsafeEngine,
};
use rusqlite::Connection;
use std::fs;
use std::path::Path;

/// The provider this repository's SQLCipher test build uses.
const PROVIDER: Provider = Provider::OpenSsl;

/// A made-up migration set to create libraries with.
static SET: MigrationSet = MigrationSet::new(
    "test-notes",
    &[Migration {
        step: 1,
        name: "settings",
        sql: "CREATE TABLE setting (id INTEGER PRIMARY KEY);",
    }],
);

fn open(db: &Path, key: &DatabaseKey) -> Result<Opened, OpenError> {
    kafkade_store::open(db, key, &app(), PROVIDER, Repair::Refuse)
}

fn open_as(db: &Path, key: &DatabaseKey, app: &AppId, repair: Repair) -> Result<Opened, OpenError> {
    kafkade_store::open(db, key, app, PROVIDER, repair)
}

/// Opening fails with `expected`, and no file in the folder changed.
fn refused_unchanged(
    dir: &TempDir,
    expected: OpenError,
    attempt: impl FnOnce() -> Result<Opened, OpenError>,
) {
    let before = snapshot(dir.path());
    let err = attempt().expect_err("must not open");
    assert_eq!(err, expected);
    assert_eq!(snapshot(dir.path()), before, "files changed");
}

/// Writes a key check whose version byte is newer than this build knows.
fn newer_key_check(db: &Path) {
    let path = beside(db, ".kchk");
    let mut bytes = fs::read(&path).expect("a key check");
    bytes[4] = 1;
    fs::write(&path, bytes).expect("write the key check");
}

#[test]
fn the_right_key_and_a_matching_key_check_open_a_writable_library() {
    for journal in [Journal::Rollback, Journal::WriteAhead] {
        let dir = TempDir::new();
        library_with_check(&dir.db(), &key(1), &app(), journal);
        let opened = open(&dir.db(), &key(1)).expect("opens");
        assert_eq!(opened.key_check, KeyCheckState::Matches);
        assert!(!opened.repaired);
        let notes: i64 = opened
            .library
            .query_row("SELECT count(*) FROM note", [], |r| r.get(0))
            .unwrap();
        assert_eq!(notes, 10);
        opened
            .library
            .execute("INSERT INTO note (body) VALUES ('written')", [])
            .expect("writable");
        drop(opened);
        assert_eq!(common::notes(&dir.db(), &key(1)), 11);
    }
}

#[test]
fn l3_another_provider_is_refused_before_any_file_is_touched() {
    let dir = TempDir::new();
    library_with_check(&dir.db(), &key(1), &app(), Journal::WriteAhead);
    for other in [Provider::CommonCrypto, Provider::LibTomCrypt] {
        refused_unchanged(
            &dir,
            OpenError::UnsafeEngine(UnsafeEngine::WrongProvider),
            || kafkade_store::open(&dir.db(), &key(1), &app(), other, Repair::Refuse),
        );
    }
    let empty = TempDir::new();
    let err = kafkade_store::create(
        &empty.db(),
        &key(1),
        &app(),
        Provider::CommonCrypto,
        &SET,
        1,
    )
    .unwrap_err();
    assert!(
        matches!(
            err,
            CreateError::NotCreated(OpenError::UnsafeEngine(UnsafeEngine::WrongProvider))
        ),
        "{err:?}"
    );
    assert!(snapshot(empty.path()).names().is_empty());
}

#[test]
fn l4_no_database_is_not_found_and_nothing_is_created() {
    let dir = TempDir::new();
    refused_unchanged(&dir, OpenError::NotFound, || open(&dir.db(), &key(1)));
    write_key_check(&dir.db(), &key(1), &app());
    refused_unchanged(&dir, OpenError::NotFound, || open(&dir.db(), &key(1)));
    fs::write(beside(&dir.db(), "-journal"), b"made-up journal").unwrap();
    refused_unchanged(&dir, OpenError::NotFound, || open(&dir.db(), &key(1)));
    assert!(!dir.db().exists());
}

#[test]
fn l5_an_empty_file_is_not_an_encrypted_library() {
    let dir = TempDir::new();
    fs::write(dir.db(), b"").unwrap();
    write_key_check(&dir.db(), &key(1), &app());
    refused_unchanged(&dir, OpenError::NotEncrypted, || open(&dir.db(), &key(1)));
}

#[test]
fn l6_an_unencrypted_database_is_not_an_encrypted_library() {
    let dir = TempDir::new();
    plain_database(&dir.db());
    refused_unchanged(&dir, OpenError::NotEncrypted, || open(&dir.db(), &key(1)));
}

#[test]
fn l7_a_wrong_key_with_a_key_check_that_doesnt_match_is_probably_the_wrong_key() {
    for journal in [Journal::Rollback, Journal::WriteAhead] {
        let dir = TempDir::new();
        library_with_check(&dir.db(), &key(1), &app(), journal);
        refused_unchanged(&dir, OpenError::ProbablyWrongKey, || {
            open(&dir.db(), &key(2))
        });
    }
}

#[test]
fn l8_a_changed_page_one_with_a_matching_key_check_is_probably_damaged() {
    let dir = TempDir::new();
    library_with_check(&dir.db(), &key(1), &app(), Journal::Rollback);
    flip_bit(&dir.db(), 1000);
    refused_unchanged(&dir, OpenError::ProbablyDamaged, || {
        open(&dir.db(), &key(1))
    });
}

#[test]
fn l9_a_database_that_doesnt_open_without_a_usable_key_check_is_unknown() {
    let missing = TempDir::new();
    library(&missing.db(), &key(1), Journal::WriteAhead);
    refused_unchanged(&missing, OpenError::WrongKeyOrDamaged, || {
        open(&missing.db(), &key(2))
    });

    let unreadable = TempDir::new();
    library(&unreadable.db(), &key(1), Journal::Rollback);
    fs::write(beside(&unreadable.db(), ".kchk"), b"not a key check").unwrap();
    refused_unchanged(&unreadable, OpenError::WrongKeyOrDamaged, || {
        open(&unreadable.db(), &key(2))
    });

    let newer = TempDir::new();
    library_with_check(&newer.db(), &key(1), &app(), Journal::Rollback);
    newer_key_check(&newer.db());
    refused_unchanged(&newer, OpenError::WrongKeyOrDamaged, || {
        open(&newer.db(), &key(2))
    });
}

#[test]
fn l10_a_database_that_opens_with_a_doubtful_key_check_opens_and_says_so() {
    let missing = TempDir::new();
    library(&missing.db(), &key(1), Journal::WriteAhead);
    let opened = open(&missing.db(), &key(1)).expect("opens");
    assert_eq!(opened.key_check, KeyCheckState::NeedsRepair);
    drop(opened);
    assert!(
        !beside(&missing.db(), ".kchk").exists(),
        "opening never writes a key check"
    );

    let unreadable = TempDir::new();
    library(&unreadable.db(), &key(1), Journal::Rollback);
    fs::write(beside(&unreadable.db(), ".kchk"), b"not a key check").unwrap();
    assert_eq!(
        open(&unreadable.db(), &key(1)).expect("opens").key_check,
        KeyCheckState::NeedsRepair
    );

    let other_app = TempDir::new();
    library_with_check(
        &other_app.db(),
        &key(1),
        &common::other_app(),
        Journal::Rollback,
    );
    assert_eq!(
        open(&other_app.db(), &key(1)).expect("opens").key_check,
        KeyCheckState::NeedsRepair
    );
}

#[test]
fn l11_a_database_that_opens_with_a_newer_key_check_leaves_it_alone() {
    let dir = TempDir::new();
    library_with_check(&dir.db(), &key(1), &app(), Journal::Rollback);
    newer_key_check(&dir.db());
    let check = fs::read(beside(&dir.db(), ".kchk")).unwrap();
    let opened = open(&dir.db(), &key(1)).expect("opens");
    assert_eq!(opened.key_check, KeyCheckState::Unsupported);
    drop(opened);
    assert_eq!(fs::read(beside(&dir.db(), ".kchk")).unwrap(), check);
}

#[test]
fn l15_a_library_another_connection_holds_is_busy() {
    for journal in [Journal::Rollback, Journal::WriteAhead] {
        let dir = TempDir::new();
        library_with_check(&dir.db(), &key(1), &app(), journal);
        let holder = hold(&dir.db(), &key(1));
        // The holder's exclusive locking mode keeps the log's index in memory, so on Windows the library looks like a
        // log without its index (plan Revision 2).
        let expected = if cfg!(windows) && journal == Journal::WriteAhead {
            OpenError::NeedsRepair
        } else {
            OpenError::Busy
        };
        refused_unchanged(&dir, expected, || open(&dir.db(), &key(1)));
        drop(holder);
        assert!(open(&dir.db(), &key(1)).is_ok());
    }
}

#[test]
fn the_key_check_is_for_this_app_only() {
    let dir = TempDir::new();
    library_with_check(&dir.db(), &key(1), &app(), Journal::Rollback);
    let opened = open_as(&dir.db(), &key(1), &common::other_app(), Repair::Refuse).expect("opens");
    assert_eq!(opened.key_check, KeyCheckState::NeedsRepair);
}

#[test]
fn l16_creating_where_anything_of_a_library_exists_is_refused() {
    for suffix in ["", "-journal", "-wal", "-shm", ".kchk"] {
        let dir = TempDir::new();
        fs::write(beside(&dir.db(), suffix), b"made-up").unwrap();
        let before = snapshot(dir.path());
        let err = kafkade_store::create(&dir.db(), &key(1), &app(), PROVIDER, &SET, 1).unwrap_err();
        assert!(
            matches!(err, CreateError::NotCreated(OpenError::AlreadyExists)),
            "with {suffix:?}: {err:?}"
        );
        assert_eq!(
            snapshot(dir.path()),
            before,
            "files changed with {suffix:?}"
        );
    }
}

/// The two kinds of journal that must be repaired, and the number of notes SQLite's recovery leaves in each: a
/// half-written transaction is undone, and a committed one in the log is kept.
/// Builds a library whose journal must be repaired.
type MakeJournal = fn(&Path, &DatabaseKey);

fn journals_to_repair() -> [(&'static str, MakeJournal, i64); 2] {
    [
        ("hot rollback journal", library_with_hot_journal, 10),
        ("log without its index", library_with_log_to_recover, 11),
    ]
}

#[test]
fn l12_a_journal_that_must_be_repaired_is_reported_and_left_alone() {
    for (what, make, _) in journals_to_repair() {
        let dir = TempDir::new();
        make(&dir.db(), &key(1));
        write_key_check(&dir.db(), &key(1), &app());
        let before = snapshot(dir.path());
        assert_eq!(
            open(&dir.db(), &key(1)).unwrap_err(),
            OpenError::NeedsRepair,
            "{what}"
        );
        assert_eq!(snapshot(dir.path()), before, "{what}: files changed");
    }
}

#[test]
fn l13_a_journal_is_repaired_when_allowed_and_the_key_check_matches() {
    for (what, make, notes) in journals_to_repair() {
        let dir = TempDir::new();
        make(&dir.db(), &key(1));
        write_key_check(&dir.db(), &key(1), &app());
        let opened =
            open_as(&dir.db(), &key(1), &app(), Repair::AllowIfKeyCheckMatches).expect(what);
        assert!(opened.repaired, "{what}");
        assert_eq!(opened.key_check, KeyCheckState::Matches, "{what}");
        let found: i64 = opened
            .library
            .query_row("SELECT count(*) FROM note", [], |r| r.get(0))
            .unwrap();
        assert_eq!(found, notes, "{what}");
    }
}

#[test]
fn l14_a_journal_isnt_repaired_unless_the_key_check_matches() {
    for (_, make, _) in journals_to_repair() {
        let missing = TempDir::new();
        make(&missing.db(), &key(1));
        refused_unchanged(&missing, OpenError::NeedsRepair, || {
            open_as(
                &missing.db(),
                &key(1),
                &app(),
                Repair::AllowIfKeyCheckMatches,
            )
        });

        let other = TempDir::new();
        make(&other.db(), &key(1));
        write_key_check(&other.db(), &key(2), &app());
        refused_unchanged(&other, OpenError::NeedsRepair, || {
            open_as(&other.db(), &key(1), &app(), Repair::AllowIfKeyCheckMatches)
        });
    }
}

#[test]
fn l17_a_newer_key_check_is_never_repaired() {
    let dir = TempDir::new();
    library_with_check(&dir.db(), &key(1), &app(), Journal::Rollback);
    newer_key_check(&dir.db());
    let opened = open(&dir.db(), &key(1)).expect("opens");
    let before = snapshot(dir.path());
    assert_eq!(
        opened
            .library
            .repair_key_check(&key(1), &app())
            .unwrap_err(),
        OpenError::KeyCheckNewer
    );
    assert_eq!(snapshot(dir.path()), before);
}

#[test]
fn l18_a_key_check_that_matches_isnt_repaired() {
    let dir = TempDir::new();
    library_with_check(&dir.db(), &key(1), &app(), Journal::Rollback);
    let opened = open(&dir.db(), &key(1)).expect("opens");
    let before = snapshot(dir.path());
    assert_eq!(
        opened
            .library
            .repair_key_check(&key(1), &app())
            .unwrap_err(),
        OpenError::KeyCheckFine
    );
    assert_eq!(snapshot(dir.path()), before);
}

#[test]
fn a_key_check_is_repaired_only_with_the_key_that_opens_the_library() {
    let dir = TempDir::new();
    library(&dir.db(), &key(1), Journal::Rollback);
    let opened = open(&dir.db(), &key(1)).expect("opens");
    assert_eq!(
        opened
            .library
            .repair_key_check(&key(2), &app())
            .unwrap_err(),
        OpenError::ProbablyWrongKey
    );
    assert!(!beside(&dir.db(), ".kchk").exists());
}

/// Spec 009, User Story 1 and SC-001: every library `create` and `open` return keeps SQLite's temporary storage, which
/// SQLCipher doesn't encrypt, in memory.
#[test]
fn temporary_storage_stays_in_memory_on_every_library() {
    fn in_memory(conn: &rusqlite::Connection, what: &str) {
        let setting: i64 = conn
            .query_row("PRAGMA temp_store", [], |r| r.get(0))
            .unwrap();
        assert_eq!(setting, 2, "{what}: temp_store");
        let options: Vec<String> = conn
            .prepare("PRAGMA compile_options")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert!(
            options.iter().any(|o| o == "TEMP_STORE=2"),
            "{what}: {options:?}"
        );
    }

    let dir = TempDir::new();
    let created = kafkade_store::create(&dir.db(), &key(1), &app(), PROVIDER, &SET, 1).unwrap();
    in_memory(&created, "created");
    in_memory(&created.into_connection(), "created, into_connection");

    let opened = open(&dir.db(), &key(1)).unwrap();
    in_memory(&opened.library, "opened");
    in_memory(&opened.library.into_connection(), "opened, into_connection");

    for (what, make, _) in journals_to_repair() {
        let dir = TempDir::new();
        make(&dir.db(), &key(1));
        write_key_check(&dir.db(), &key(1), &app());
        let opened =
            open_as(&dir.db(), &key(1), &app(), Repair::AllowIfKeyCheckMatches).expect(what);
        assert!(opened.repaired, "{what}");
        in_memory(&opened.library, what);
    }
}

/// L28 (spec 010, FR-023): opening or inspecting a library this process holds leaves that connection its locks, so
/// another process still finds the library busy. On Linux and macOS, closing any handle to the file would release them.
#[test]
fn l28_opening_and_inspecting_keep_the_locks_a_connection_in_this_process_holds() {
    const BUSY: i32 = rusqlite::ffi::SQLITE_BUSY;
    for journal in [Journal::Rollback, Journal::WriteAhead] {
        let dir = TempDir::new();
        library_with_check(&dir.db(), &key(1), &app(), journal);
        assert_eq!(read_from_another_process(&dir.db()), Ok(()), "{journal:?}");
        let holder = hold(&dir.db(), &key(1));
        assert_eq!(
            read_from_another_process(&dir.db()).map_err(|c| c & 0xff),
            Err(BUSY),
            "{journal:?}: the holder must lock out another process"
        );
        // As row L15's test: on Windows a holder in exclusive mode leaves a log without its index.
        let expected = if cfg!(windows) && journal == Journal::WriteAhead {
            OpenError::NeedsRepair
        } else {
            OpenError::Busy
        };
        assert_eq!(
            open(&dir.db(), &key(1)).unwrap_err(),
            expected,
            "{journal:?}"
        );
        assert_eq!(
            read_from_another_process(&dir.db()).map_err(|c| c & 0xff),
            Err(BUSY),
            "{journal:?}: opening released the holder's locks"
        );
        let inspected = kafkade_store::inspect(&dir.db(), &key(1), &app(), PROVIDER);
        if expected == OpenError::Busy {
            assert_eq!(inspected.unwrap_err(), OpenError::Busy, "{journal:?}");
        }
        assert_eq!(
            read_from_another_process(&dir.db()).map_err(|c| c & 0xff),
            Err(BUSY),
            "{journal:?}: inspecting released the holder's locks"
        );
        drop(holder);
    }
}

/// Spec 010, research R11: an unencrypted database with a journal to roll back is not an encrypted library, whether
/// repair is allowed or not, and is never repaired.
#[test]
fn an_unencrypted_database_with_a_hot_journal_is_not_encrypted_and_never_repaired() {
    let dir = TempDir::new();
    let work = TempDir::new();
    plain_database(&work.db());
    let writer = rusqlite::Connection::open(work.db()).expect("open the unencrypted database");
    writer
        .execute_batch(
            "PRAGMA cache_size = 2; BEGIN;
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000)
             INSERT INTO note (body) SELECT printf('%.500c', 'x') FROM n;",
        )
        .expect("write part way");
    fs::copy(work.db(), dir.db()).expect("copy the database");
    fs::copy(
        beside(&work.db(), "-journal"),
        beside(&dir.db(), "-journal"),
    )
    .expect("copy the journal");
    writer.execute_batch("ROLLBACK;").expect("roll back");
    write_key_check(&dir.db(), &key(1), &app());
    for repair in [Repair::Refuse, Repair::AllowIfKeyCheckMatches] {
        refused_unchanged(&dir, OpenError::NotEncrypted, || {
            open_as(&dir.db(), &key(1), &app(), repair)
        });
    }
}

/// L27 (spec 010, FR-022): a write-ahead-log library with a stray journal and no log opens, and with a wrong key is
/// refused with every file as it was.
#[test]
fn l27_a_write_ahead_library_with_a_stray_journal_is_read_without_writing() {
    for journal in [&b""[..], &[0u8; 512][..]] {
        let dir = TempDir::new();
        library_with_check(&dir.db(), &key(1), &app(), Journal::WriteAhead);
        fs::write(beside(&dir.db(), "-journal"), journal).expect("write a stray journal");
        refused_unchanged(&dir, OpenError::ProbablyWrongKey, || {
            open(&dir.db(), &key(2))
        });
        open(&dir.db(), &key(1)).expect("opens with its key");
    }
}

/// A made-up two-step set to classify libraries behind a hot journal against.
static STANDING_SET: MigrationSet = MigrationSet::new(
    "test-standing",
    &[
        Migration {
            step: 1,
            name: "tags",
            sql: "CREATE TABLE tag (id INTEGER PRIMARY KEY);",
        },
        Migration {
            step: 2,
            name: "labels",
            sql: "CREATE TABLE label (id INTEGER PRIMARY KEY);",
        },
    ],
);

/// A made-up set that isn't the app's.
static ANOTHER_SET: MigrationSet = MigrationSet::new(
    "test-another",
    &[Migration {
        step: 1,
        name: "things",
        sql: "CREATE TABLE thing (id INTEGER PRIMARY KEY);",
    }],
);

type Prepare = fn(&mut Connection);

/// Each standing a library behind a hot journal can have at its last commit, and how to commit it.
fn committed_standings() -> [(&'static str, Prepare, Standing); 6] {
    [
        (
            "part way",
            |c| {
                STANDING_SET.migrate_to(c, 1).unwrap();
            },
            Standing::PartWay { step: 1, last: 2 },
        ),
        (
            "complete",
            |c| {
                STANDING_SET.migrate(c).unwrap();
            },
            Standing::Complete { step: 2 },
        ),
        (
            "newer",
            |c| {
                STANDING_SET.migrate(c).unwrap();
                c.execute_batch("PRAGMA user_version = 3;").unwrap();
            },
            Standing::Newer { found: 3, known: 2 },
        ),
        (
            "another set",
            |c| {
                ANOTHER_SET.migrate(c).unwrap();
            },
            Standing::AnotherSet,
        ),
        ("unmarked, not empty", |_| {}, Standing::UnmarkedNotEmpty),
        (
            "unmarked, numbered",
            |c| c.execute_batch("PRAGMA user_version = 5;").unwrap(),
            Standing::UnmarkedNumbered { found: 5 },
        ),
    ]
}

#[test]
fn l29_opening_with_repair_reports_the_header_the_rollback_restored() {
    for (what, prepare, standing) in committed_standings() {
        let dir = TempDir::new();
        let before = library_with_hot_journal_from(&dir.db(), &key(1), prepare);
        write_key_check(&dir.db(), &key(1), &app());
        let inspected = kafkade_store::inspect(&dir.db(), &key(1), &app(), PROVIDER).expect(what);
        assert_eq!(
            inspected.database,
            Database::NeedsRepair(RepairReason::RollbackJournal),
            "{what}"
        );

        let opened =
            open_as(&dir.db(), &key(1), &app(), Repair::AllowIfKeyCheckMatches).expect(what);
        assert!(opened.repaired, "{what}");
        assert_eq!(
            (opened.header.application_id, opened.header.user_version),
            (before.application_id, before.user_version),
            "{what}: the header must be the restored one, not the interrupted transaction's"
        );
        assert_eq!(opened.header.journal, JournalFormat::Rollback, "{what}");
        assert_eq!(
            opened.header.standing(&STANDING_SET).unwrap(),
            standing,
            "{what}"
        );

        // The app refuses or accepts; either way, dropping the library leaves only the rollback.
        drop(opened);
        assert!(
            !beside(&dir.db(), "-journal").exists(),
            "{what}: the journal was rolled back and removed"
        );
        assert_eq!(committed(&dir.db(), &key(1)), before, "{what}");
    }
}

#[test]
fn l29_without_a_matching_key_check_nothing_is_rolled_back() {
    let prepare: Prepare = |c| {
        STANDING_SET.migrate(c).unwrap();
        c.execute_batch("PRAGMA user_version = 3;").unwrap();
    };
    let missing = TempDir::new();
    library_with_hot_journal_from(&missing.db(), &key(1), prepare);
    refused_unchanged(&missing, OpenError::NeedsRepair, || {
        open_as(
            &missing.db(),
            &key(1),
            &app(),
            Repair::AllowIfKeyCheckMatches,
        )
    });

    let other = TempDir::new();
    library_with_hot_journal_from(&other.db(), &key(1), prepare);
    write_key_check(&other.db(), &key(2), &app());
    refused_unchanged(&other, OpenError::NeedsRepair, || {
        open_as(&other.db(), &key(1), &app(), Repair::AllowIfKeyCheckMatches)
    });

    let newer = TempDir::new();
    library_with_hot_journal_from(&newer.db(), &key(1), prepare);
    write_key_check(&newer.db(), &key(1), &app());
    newer_key_check(&newer.db());
    refused_unchanged(&newer, OpenError::NeedsRepair, || {
        open_as(&newer.db(), &key(1), &app(), Repair::AllowIfKeyCheckMatches)
    });
}

#[test]
fn l30_the_header_opening_reports_is_the_one_inspecting_reads() {
    for journal in [Journal::Rollback, Journal::WriteAhead] {
        let dir = TempDir::new();
        library_with_check(&dir.db(), &key(1), &app(), journal);
        let inspected = kafkade_store::inspect(&dir.db(), &key(1), &app(), PROVIDER).unwrap();
        let Database::Readable(header) = inspected.database else {
            panic!("{journal:?}: {:?}", inspected.database);
        };
        let opened = open(&dir.db(), &key(1)).unwrap();
        assert!(!opened.repaired);
        assert_eq!(opened.header, header, "{journal:?}");
    }
}

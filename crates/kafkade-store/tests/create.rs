#![cfg(feature = "sqlcipher-tests")]
//! Creating a library (spec 005, User Story 1; spec 010, User Story 2), and repairing its key check (spec 005, User
//! Story 4).

mod common;
use common::*;
use kafkade_store::{
    CreateError, CreateWithError, FirstRowsChange, KeyCheckState, Library, Migration, MigrationSet,
    OpenError, Progress, Provider, Repair, StepId, StoreError,
};
use std::fs;
use std::path::Path;

const PROVIDER: Provider = Provider::OpenSsl;

static STEPS: &[Migration] = &[
    Migration {
        step: 1,
        name: "notes",
        sql: "CREATE TABLE note (id INTEGER PRIMARY KEY, body TEXT NOT NULL);",
    },
    Migration {
        step: 2,
        name: "tags",
        sql: "CREATE TABLE tag (id INTEGER PRIMARY KEY, name TEXT NOT NULL);",
    },
];
static SET: MigrationSet = MigrationSet::new("test-notes", STEPS);

fn create(db: &Path, set: &MigrationSet, step: u32) -> Result<Library, CreateError> {
    kafkade_store::create(db, &key(1), &app(), PROVIDER, set, step)
}

/// The library's files, and nothing else, are in the folder.
fn only_the_library(dir: &TempDir) {
    assert_eq!(
        snapshot(dir.path()).names(),
        ["library.db", "library.db.kchk"]
    );
}

#[test]
fn a_new_library_is_encrypted_migrated_and_matches_its_key_check() {
    let dir = TempDir::new();
    let library = create(&dir.db(), &SET, SET.last_step()).expect("creates");
    assert_eq!(
        SET.progress(&library).unwrap(),
        Progress::At { step: 2, last: 2 }
    );
    library
        .execute("INSERT INTO note (body) VALUES ('made-up')", [])
        .unwrap();
    drop(library);

    only_the_library(&dir);
    let start = fs::read(dir.db()).unwrap();
    assert_ne!(
        &start[..16],
        b"SQLite format 3\0",
        "the file must be encrypted"
    );
    assert!(
        rusqlite::Connection::open(dir.db())
            .unwrap()
            .query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))
            .is_err(),
        "it must not read without the key"
    );

    let opened =
        kafkade_store::open(&dir.db(), &key(1), &app(), PROVIDER, Repair::Refuse).expect("opens");
    assert_eq!(opened.key_check, KeyCheckState::Matches);
    let notes: i64 = opened
        .library
        .query_row("SELECT count(*) FROM note", [], |r| r.get(0))
        .unwrap();
    assert_eq!(notes, 1);
}

#[test]
fn a_library_can_be_created_at_an_earlier_step_of_its_set() {
    let dir = TempDir::new();
    let mut library = create(&dir.db(), &SET, 1).expect("creates");
    assert_eq!(
        SET.progress(&library).unwrap(),
        Progress::At { step: 1, last: 2 }
    );
    assert_eq!(
        SET.migrate(&mut library).unwrap(),
        Progress::At { step: 2, last: 2 }
    );
}

/// L26: an invalid set, or a step outside it, is refused before any file is touched.
#[test]
fn l26_an_invalid_set_or_step_is_refused_before_any_file_is_touched() {
    static GAP: &[Migration] = &[Migration {
        step: 2,
        name: "tags",
        sql: "CREATE TABLE tag (id INTEGER PRIMARY KEY);",
    }];
    let gap = MigrationSet::new("test-gap", GAP);
    for (set, step) in [(&gap, 2), (&SET, 0), (&SET, 3)] {
        let dir = TempDir::new();
        let leftover = beside(&dir.db(), ".creating-0011223344556677");
        fs::write(&leftover, b"half made").unwrap();
        let before = snapshot(dir.path());
        let err = create(&dir.db(), set, step).unwrap_err();
        assert!(
            matches!(err, CreateError::Migration(StoreError::InvalidSet { .. })),
            "{err:?}"
        );
        assert!(!err.published());
        assert_eq!(snapshot(dir.path()), before, "step {step}");
    }
}

/// L25: a step that fails is reported, and nothing appears at the path.
#[test]
fn l25_a_failing_step_is_reported_and_nothing_appears() {
    static BROKEN: &[Migration] = &[
        STEPS[0],
        Migration {
            step: 2,
            name: "broken",
            sql: "CREATE TABLE note (id INTEGER PRIMARY KEY);",
        },
    ];
    let broken = MigrationSet::new("test-notes", BROKEN);
    let dir = TempDir::new();
    let err = create(&dir.db(), &broken, 2).unwrap_err();
    assert!(
        matches!(
            err,
            CreateError::Migration(StoreError::StepFailed {
                at: StepId { step: 2, .. },
                ..
            })
        ),
        "{err:?}"
    );
    assert!(!err.published());
    let inspection = kafkade_store::inspect(&dir.db(), &key(1), &app(), PROVIDER).unwrap();
    assert!(!inspection.present.any_library_file());

    create(&dir.db(), &SET, 2).expect("the next creation succeeds");
    only_the_library(&dir);
}

/// L16 on the new signature: any of the library's files is refused, with nothing changed.
#[test]
fn l16_creating_where_a_library_file_is_refused_unchanged() {
    for suffix in ["", "-journal", "-wal", "-shm", ".kchk"] {
        let dir = TempDir::new();
        fs::write(beside(&dir.db(), suffix), b"made-up").unwrap();
        let before = snapshot(dir.path());
        let err = create(&dir.db(), &SET, 2).unwrap_err();
        assert!(
            matches!(err, CreateError::NotCreated(OpenError::AlreadyExists)),
            "{suffix}: {err:?}"
        );
        assert!(!err.published());
        assert_eq!(snapshot(dir.path()), before, "{suffix}");
    }
}

#[test]
fn leftovers_of_an_interrupted_create_are_removed_and_never_opened() {
    let dir = TempDir::new();
    fs::write(
        beside(&dir.db(), ".creating-0011223344556677"),
        b"half made",
    )
    .unwrap();
    fs::write(
        beside(&dir.db(), ".creating-0011223344556677-journal"),
        b"half made",
    )
    .unwrap();
    assert_eq!(
        kafkade_store::open(&dir.db(), &key(1), &app(), PROVIDER, Repair::Refuse).unwrap_err(),
        OpenError::NotFound
    );
    create(&dir.db(), &SET, 2).expect("creates");
    only_the_library(&dir);
}

#[test]
fn a_missing_key_check_is_repaired_and_then_matches() {
    let dir = TempDir::new();
    drop(create(&dir.db(), &SET, 2).expect("creates"));
    fs::remove_file(beside(&dir.db(), ".kchk")).unwrap();

    let opened =
        kafkade_store::open(&dir.db(), &key(1), &app(), PROVIDER, Repair::Refuse).expect("opens");
    assert_eq!(opened.key_check, KeyCheckState::NeedsRepair);
    opened
        .library
        .repair_key_check(&key(1), &app())
        .expect("repairs");
    drop(opened);

    let reopened =
        kafkade_store::open(&dir.db(), &key(1), &app(), PROVIDER, Repair::Refuse).expect("opens");
    assert_eq!(reopened.key_check, KeyCheckState::Matches);
}

/// Spec 011, row L35: creating isn't refused by the lease's file, and leaves it.
#[test]
fn l35_creating_beside_the_lease_s_file_keeps_it() {
    let dir = TempDir::new();
    let lease = kafkade_store::Lease::exclusive(&dir.db(), std::time::Duration::ZERO).unwrap();
    // A leftover from an earlier attempt, which creating removes, beside the lease's file, which it keeps.
    fs::write(
        dir.path().join("library.db.creating-0123456789abcdef"),
        b"made-up leftover",
    )
    .unwrap();
    let library = create(&dir.db(), &SET, SET.last_step()).expect("create beside the lease");
    drop(library);
    drop(lease);
    let names = snapshot(dir.path());
    assert!(
        names.entry("library.db.lease").is_some(),
        "{:?}",
        names.names()
    );
    assert!(
        names
            .entry("library.db.creating-0123456789abcdef")
            .is_none()
    );
}

/// Spec 014, FR-001 and FR-002 (row L46, finished): the library `create_with` makes holds the step's first rows the
/// first time it opens, at the creation step, with a matching key check.
#[test]
fn the_first_rows_are_in_the_new_library() {
    let dir = TempDir::new();
    let db = dir.db();

    let library = kafkade_store::create_with(&db, &key(1), &app(), PROVIDER, &SET, 2, |tx| {
        tx.execute(
            "INSERT INTO note (id, body) VALUES (1, 'made-up first row')",
            [],
        )?;
        Ok::<(), rusqlite::Error>(())
    })
    .expect("create with first rows");
    drop(library);

    only_the_library(&dir);
    let opened = kafkade_store::open(&db, &key(1), &app(), PROVIDER, Repair::Refuse).expect("open");
    assert_eq!(opened.key_check, KeyCheckState::Matches);
    assert_eq!(
        SET.progress(&opened.library).expect("progress"),
        Progress::At { step: 2, last: 2 }
    );
    let body: String = opened
        .library
        .into_connection()
        .query_row("SELECT body FROM note WHERE id = 1", [], |row| row.get(0))
        .expect("the first row");
    assert_eq!(body, "made-up first row");
}

/// Spec 014, research R1: the step sees the schema of the creation step, and no later step's.
#[test]
fn a_step_sees_the_creation_step_schema() {
    let dir = TempDir::new();
    let mut seen = Vec::new();

    kafkade_store::create_with(&dir.db(), &key(1), &app(), PROVIDER, &SET, 1, |tx| {
        let mut names =
            tx.prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name")?;
        seen = names
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<_, _>>()?;
        Ok::<(), rusqlite::Error>(())
    })
    .expect("create with first rows");

    assert_eq!(seen, ["note"]);
}

/// A made-up failure an app's step might return.
#[derive(Debug, PartialEq)]
struct Declined(u8);

/// Creates with first rows from SQL, the way an app's step would run it.
fn create_running(dir: &TempDir, sql: &str) -> Result<Library, CreateWithError<rusqlite::Error>> {
    kafkade_store::create_with(&dir.db(), &key(1), &app(), PROVIDER, &SET, 2, |tx| {
        tx.execute(
            "INSERT INTO note (id, body) VALUES (1, 'made-up first row')",
            [],
        )?;
        tx.execute_batch(sql)
    })
}

/// No file at all is left in the folder: no library file and no leftover.
fn nothing_left(dir: &TempDir, case: &str) {
    assert!(
        snapshot(dir.path()).names().is_empty(),
        "{case}: {:?}",
        snapshot(dir.path()).names()
    );
}

/// The notes in a library, by opening it afresh.
fn notes(dir: &TempDir) -> Vec<String> {
    let opened =
        kafkade_store::open(&dir.db(), &key(1), &app(), PROVIDER, Repair::Refuse).expect("open");
    let conn = opened.library.into_connection();
    let mut query = conn.prepare("SELECT body FROM note ORDER BY id").unwrap();
    query
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// Spec 014, FR-004 and row L47: a step that fails, after writing a row, gives the app its own failure, and nothing
/// appears at the path.
#[test]
fn l47_a_failing_step_returns_its_failure_and_nothing_appears() {
    let dir = TempDir::new();
    let err = kafkade_store::create_with(&dir.db(), &key(1), &app(), PROVIDER, &SET, 2, |tx| {
        tx.execute("INSERT INTO note (id, body) VALUES (1, 'made-up')", [])
            .map_err(|_| Declined(0))?;
        Err(Declined(7))
    })
    .unwrap_err();

    assert!(
        matches!(err, CreateWithError::FirstRows(Declined(7))),
        "{err:?}"
    );
    assert!(!err.published());
    nothing_left(&dir, "a failing step");
}

/// Spec 014, User Story 2: after a failed step, the next creation holds only its own rows.
#[test]
fn a_second_create_with_after_a_failed_step_has_only_its_rows() {
    let dir = TempDir::new();
    let failed = kafkade_store::create_with(&dir.db(), &key(1), &app(), PROVIDER, &SET, 2, |tx| {
        tx.execute(
            "INSERT INTO note (id, body) VALUES (1, 'from the failed try')",
            [],
        )
        .map_err(|_| Declined(0))?;
        Err(Declined(1))
    });
    assert!(matches!(
        failed,
        Err(CreateWithError::FirstRows(Declined(1)))
    ));

    let second = kafkade_store::create_with(&dir.db(), &key(1), &app(), PROVIDER, &SET, 2, |tx| {
        tx.execute(
            "INSERT INTO note (id, body) VALUES (2, 'from the second try')",
            [],
        )
        .map(|_| ())
    })
    .expect("the second creation succeeds");
    drop(second);

    only_the_library(&dir);
    assert_eq!(notes(&dir), ["from the second try"]);
}

/// Spec 014, FR-005 and row L48: a step that ends the transaction, changes the library's marks or moves temporary
/// storage to a file is refused, and nothing appears at the path.
#[test]
fn l48_a_step_that_changes_what_the_store_protects_is_refused() {
    let cases = [
        ("COMMIT", FirstRowsChange::Transaction),
        ("PRAGMA user_version = 99", FirstRowsChange::Marks),
        ("PRAGMA application_id = 7", FirstRowsChange::Marks),
        (
            "PRAGMA temp_store = FILE",
            FirstRowsChange::TemporaryStorage,
        ),
    ];
    for (sql, change) in cases {
        let dir = TempDir::new();
        let err = create_running(&dir, sql).unwrap_err();
        assert!(
            matches!(&err, CreateWithError::Store(CreateError::FirstRowsRefused(got)) if *got == change),
            "{sql}: {err:?}"
        );
        assert!(!err.published(), "{sql}");
        nothing_left(&dir, sql);
    }
}

/// Spec 014, FR-005 and row L49: a step that changes the key with SQLCipher's rekey, which succeeds inside the
/// transaction, is refused, and nothing appears at the path.
#[test]
fn l49_a_step_that_changes_the_key_is_refused() {
    let dir = TempDir::new();
    let other: String = key(2).expose().iter().map(|b| format!("{b:02x}")).collect();
    let err = create_running(&dir, &format!("PRAGMA rekey = \"x'{other}'\";")).unwrap_err();
    assert!(
        matches!(
            err,
            CreateWithError::Store(CreateError::FirstRowsRefused(FirstRowsChange::Key))
        ),
        "{err:?}"
    );
    assert!(!err.published());
    nothing_left(&dir, "rekey");
}

/// Spec 014, FR-012 and row L50: SQLite ignores a journal mode change inside a transaction, so a step that tries one
/// still gets a library in rollback format, with its rows.
#[test]
fn l50_a_step_cant_change_the_journal_format() {
    let dir = TempDir::new();
    let library = create_running(&dir, "PRAGMA journal_mode = WAL").expect("created");
    let mode: String = library
        .into_connection()
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .unwrap();
    assert_eq!(mode, "delete");
    only_the_library(&dir);
    assert_eq!(notes(&dir), ["made-up first row"]);
}

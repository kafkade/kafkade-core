#![cfg(feature = "sqlcipher-tests")]
//! Creating a library (spec 005, User Story 1; spec 010, User Story 2), and repairing its key check (spec 005, User
//! Story 4).

mod common;
use common::*;
use kafkade_store::{
    CreateError, KeyCheckState, Library, Migration, MigrationSet, OpenError, Progress, Provider,
    Repair, StepId, StoreError,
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

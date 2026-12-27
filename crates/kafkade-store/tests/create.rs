#![cfg(feature = "sqlcipher-tests")]
//! Creating a library (spec 005, User Story 1), and repairing its key check (User Story 4).

mod common;
use common::*;
use kafkade_store::{KeyCheckState, Migration, MigrationSet, Provider, Repair};
use std::fs;

const PROVIDER: Provider = Provider::OpenSsl;

static STEPS: &[Migration] = &[Migration {
    step: 1,
    name: "notes",
    sql: "CREATE TABLE note (id INTEGER PRIMARY KEY, body TEXT NOT NULL);",
}];
static SET: MigrationSet = MigrationSet::new("test-notes", STEPS);

#[test]
fn a_new_library_is_encrypted_empty_and_matches_its_key_check() {
    let dir = TempDir::new();
    let mut library = kafkade_store::create(&dir.db(), &key(1), &app(), PROVIDER).expect("creates");
    SET.migrate(&mut library)
        .expect("the runner sees an empty, unmarked database");
    library
        .execute("INSERT INTO note (body) VALUES ('made-up')", [])
        .unwrap();
    drop(library);

    assert_eq!(
        snapshot(dir.path()).names(),
        ["library.db", "library.db.kchk"]
    );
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
fn leftovers_of_an_interrupted_create_are_removed_and_never_opened() {
    let dir = TempDir::new();
    fs::write(
        beside(&dir.db(), ".creating-0011223344556677"),
        b"half made",
    )
    .unwrap();
    assert_eq!(
        kafkade_store::open(&dir.db(), &key(1), &app(), PROVIDER, Repair::Refuse).unwrap_err(),
        kafkade_store::OpenError::NotFound
    );
    kafkade_store::create(&dir.db(), &key(1), &app(), PROVIDER).expect("creates");
    assert_eq!(
        snapshot(dir.path()).names(),
        ["library.db", "library.db.kchk"]
    );
}

#[test]
fn a_missing_key_check_is_repaired_and_then_matches() {
    let dir = TempDir::new();
    drop(kafkade_store::create(&dir.db(), &key(1), &app(), PROVIDER).expect("creates"));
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

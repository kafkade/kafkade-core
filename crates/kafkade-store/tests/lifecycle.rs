#![cfg(feature = "sqlcipher-tests")]
//! The whole life of a library, with made-up data (spec 005, SC-007).

mod common;
use common::*;
use kafkade_crypt::DatabaseKey;
use kafkade_store::{KeyCheckState, Migration, MigrationSet, OpenError, Provider, Repair};
use std::fs;

const PROVIDER: Provider = Provider::OpenSsl;

static STEPS: &[Migration] = &[
    Migration {
        step: 1,
        name: "notes",
        sql: "CREATE TABLE note (id INTEGER PRIMARY KEY, body TEXT NOT NULL);",
    },
    Migration {
        step: 2,
        name: "note_tags",
        sql: "ALTER TABLE note ADD COLUMN tag TEXT;",
    },
];
static SET: MigrationSet = MigrationSet::new("lifecycle-notes", STEPS);

#[test]
fn a_library_lives_its_whole_life() {
    let dir = TempDir::new();
    let key = DatabaseKey::generate().expect("a key from kafkade-crypt");

    let mut library = kafkade_store::create(&dir.db(), &key, &app(), PROVIDER).expect("creates");
    SET.migrate(&mut library).expect("migrates");
    library
        .execute(
            "INSERT INTO note (body, tag) VALUES ('made-up note', 'test')",
            [],
        )
        .expect("writes");
    drop(library);

    let opened =
        kafkade_store::open(&dir.db(), &key, &app(), PROVIDER, Repair::Refuse).expect("reopens");
    assert_eq!(opened.key_check, KeyCheckState::Matches);
    let notes: i64 = opened
        .library
        .query_row("SELECT count(*) FROM note", [], |r| r.get(0))
        .unwrap();
    assert_eq!(notes, 1);
    drop(opened);

    let other = DatabaseKey::generate().expect("another key");
    assert_eq!(
        kafkade_store::open(&dir.db(), &other, &app(), PROVIDER, Repair::Refuse).unwrap_err(),
        OpenError::ProbablyWrongKey
    );

    let damaged = TempDir::new();
    fs::copy(dir.db(), damaged.db()).unwrap();
    fs::copy(beside(&dir.db(), ".kchk"), beside(&damaged.db(), ".kchk")).unwrap();
    flip_bit(&damaged.db(), 1000);
    assert_eq!(
        kafkade_store::open(&damaged.db(), &key, &app(), PROVIDER, Repair::Refuse).unwrap_err(),
        OpenError::ProbablyDamaged
    );

    fs::remove_file(beside(&dir.db(), ".kchk")).unwrap();
    let opened =
        kafkade_store::open(&dir.db(), &key, &app(), PROVIDER, Repair::Refuse).expect("opens");
    assert_eq!(opened.key_check, KeyCheckState::NeedsRepair);
    opened
        .library
        .repair_key_check(&key, &app())
        .expect("repairs");
    drop(opened);

    let opened =
        kafkade_store::open(&dir.db(), &key, &app(), PROVIDER, Repair::Refuse).expect("opens");
    assert_eq!(opened.key_check, KeyCheckState::Matches);
    let mut library = opened.library;
    SET.migrate(&mut library).expect("nothing left to migrate");
}

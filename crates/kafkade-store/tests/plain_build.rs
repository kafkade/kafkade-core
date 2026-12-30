#![cfg(not(feature = "sqlcipher-tests"))]
//! Without SQLCipher, every create and open is refused and leaves the folder as it was (row L1, SC-004).

mod common;
use common::*;
use kafkade_store::{
    CreateError, Migration, MigrationSet, OpenError, Provider, Repair, UnsafeEngine,
};

static SET: MigrationSet = MigrationSet::new(
    "test-notes",
    &[Migration {
        step: 1,
        name: "notes",
        sql: "CREATE TABLE note (id INTEGER PRIMARY KEY);",
    }],
);

fn refused(result: OpenError) {
    assert!(
        matches!(
            result,
            OpenError::UnsafeEngine(UnsafeEngine::NotSqlcipher | UnsafeEngine::KeySupportNotBuilt)
        ),
        "{result:?}"
    );
}

/// Row L1 of the format's "Local library" refusal rows.
#[test]
fn l1_creating_without_sqlcipher_is_refused_and_creates_nothing() {
    let dir = TempDir::new();
    let err =
        kafkade_store::create(&dir.db(), &key(1), &app(), Provider::OpenSsl, &SET, 1).unwrap_err();
    match err {
        CreateError::NotCreated(err) => refused(err),
        other => panic!("{other:?}"),
    }
    assert!(snapshot(dir.path()).names().is_empty());
}

/// Row L1 of the format's "Local library" refusal rows.
#[test]
fn l1_opening_without_sqlcipher_is_refused_and_changes_nothing() {
    let dir = TempDir::new();
    let err = kafkade_store::open(
        &dir.db(),
        &key(1),
        &app(),
        Provider::OpenSsl,
        Repair::Refuse,
    )
    .unwrap_err();
    refused(err);
    assert!(snapshot(dir.path()).names().is_empty());

    plain_database(&dir.db());
    let before = snapshot(dir.path());
    let err = kafkade_store::open(
        &dir.db(),
        &key(1),
        &app(),
        Provider::OpenSsl,
        Repair::Refuse,
    )
    .unwrap_err();
    refused(err);
    assert_eq!(snapshot(dir.path()), before);
}

/// Row L1 for inspecting (spec 010, FR-007): refused before any file is touched.
#[test]
fn l1_inspecting_without_sqlcipher_is_refused_and_touches_nothing() {
    let dir = TempDir::new();
    plain_database(&dir.db());
    let before = snapshot(dir.path());
    let err = kafkade_store::inspect(&dir.db(), &key(1), &app(), Provider::OpenSsl).unwrap_err();
    refused(err);
    assert_eq!(snapshot(dir.path()), before);
}

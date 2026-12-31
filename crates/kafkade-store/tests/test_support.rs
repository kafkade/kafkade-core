#![cfg(all(feature = "test-support", feature = "sqlcipher-tests"))]
//! Spec 012, O12: an app's tests build inspection values without files, equal to the real ones.

mod common;
use common::*;
use kafkade_store::{
    Database, Header, Inspection, JournalFormat, KeyCheckState, Migration, MigrationSet, Present,
    Provider,
};

static SET: MigrationSet = MigrationSet::new(
    "test-notes",
    &[Migration {
        step: 1,
        name: "settings",
        sql: "CREATE TABLE setting (id INTEGER PRIMARY KEY);",
    }],
);

#[test]
fn built_values_equal_what_inspecting_reports() {
    let dir = TempDir::new();
    let library =
        kafkade_store::create(&dir.db(), &key(1), &app(), Provider::OpenSsl, &SET, 1).unwrap();
    drop(library);
    let real = kafkade_store::inspect(&dir.db(), &key(1), &app(), Provider::OpenSsl).unwrap();
    let Database::Readable(real_header) = real.database else {
        panic!("{:?}", real.database);
    };

    let present = Present::new(true, false, false, false, true, false, false, false);
    let header = Header::new(real_header.application_id, 1, JournalFormat::Rollback, true);
    let built = Inspection::new(
        present,
        Some(KeyCheckState::Matches),
        Database::Readable(header),
    );
    assert_eq!(built, real);
    assert_eq!(
        header.standing(&SET).unwrap(),
        real_header.standing(&SET).unwrap()
    );

    let empty = TempDir::new();
    let nothing = kafkade_store::inspect(&empty.db(), &key(1), &app(), Provider::OpenSsl).unwrap();
    assert_eq!(
        Inspection::new(
            Present::new(false, false, false, false, false, false, false, false),
            None,
            Database::Absent
        ),
        nothing
    );
}

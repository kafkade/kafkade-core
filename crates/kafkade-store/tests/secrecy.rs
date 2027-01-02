#![cfg(feature = "sqlcipher-tests")]
//! No result's text, and no debug output, contains the key or the path (spec 005, FR-005 and SC-006).

mod common;
use common::*;
use kafkade_crypt::DatabaseKey;
use kafkade_store::{
    CreateError, CreateWithError, FirstRowsChange, Migration, MigrationSet, OpenError, Provider,
    Repair, StoreError,
};

/// A made-up migration set to create libraries with.
static SET: MigrationSet = MigrationSet::new(
    "test-notes",
    &[Migration {
        step: 1,
        name: "settings",
        sql: "CREATE TABLE setting (id INTEGER PRIMARY KEY);",
    }],
);

use std::fs;
use std::path::Path;

const PROVIDER: Provider = Provider::OpenSsl;

/// A made-up key whose bytes are printable, so a raw copy in text would show.
const KEY_BYTES: &[u8; 32] = b"made-up key, never a real one 01";

fn the_key() -> DatabaseKey {
    DatabaseKey::from_bytes(KEY_BYTES)
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Fails if `text` contains the key in raw, hexadecimal or Base64 form, or any part of the folder's path.
fn assert_secret_free(text: &str, dir: &Path) {
    let hex: String = KEY_BYTES.iter().map(|b| format!("{b:02x}")).collect();
    let forms = [
        String::from_utf8_lossy(KEY_BYTES).into_owned(),
        hex.clone(),
        hex.to_uppercase(),
        base64(KEY_BYTES),
        base64(KEY_BYTES).trim_end_matches('=').to_owned(),
    ];
    for form in &forms {
        assert!(!text.contains(form.as_str()), "{text:?} contains the key");
    }
    // Any 8 bytes in a row of the key would be too many.
    for window in KEY_BYTES.windows(8) {
        assert!(
            !text.contains(std::str::from_utf8(window).unwrap()),
            "{text:?} contains part of the key"
        );
    }
    for part in [
        dir.to_string_lossy().into_owned(),
        dir.file_name().unwrap().to_string_lossy().into_owned(),
    ] {
        assert!(!text.contains(&part), "{text:?} contains the path");
    }
    assert!(
        !text.contains("library.db"),
        "{text:?} contains the file name"
    );
}

fn check(result: &Result<kafkade_store::Opened, OpenError>, dir: &Path) {
    match result {
        Ok(opened) => assert_secret_free(&format!("{opened:?}"), dir),
        Err(e) => {
            assert_secret_free(&e.to_string(), dir);
            assert_secret_free(&format!("{e:?}"), dir);
        }
    }
}

#[test]
fn nothing_secret_appears_in_any_result() {
    let dir = TempDir::new();
    let db = dir.db();
    let open = |repair| kafkade_store::open(&db, &the_key(), &app(), PROVIDER, repair);

    check(&open(Repair::Refuse), dir.path()); // not found
    fs::write(&db, b"").unwrap();
    check(&open(Repair::Refuse), dir.path()); // not encrypted
    fs::remove_file(&db).unwrap();

    let created = kafkade_store::create(&db, &the_key(), &app(), PROVIDER, &SET, 1);
    assert_secret_free(&format!("{created:?}"), dir.path());
    drop(created);
    let again = kafkade_store::create(&db, &the_key(), &app(), PROVIDER, &SET, 1);
    assert_secret_free(&format!("{again:?}"), dir.path()); // already exists

    let opened = open(Repair::Refuse);
    check(&opened, dir.path());
    let repair = opened.unwrap().library.repair_key_check(&the_key(), &app());
    assert_eq!(repair, Err(OpenError::KeyCheckFine));
    assert_secret_free(&format!("{repair:?}"), dir.path());

    check(
        &kafkade_store::open(&db, &key(9), &app(), PROVIDER, Repair::Refuse),
        dir.path(),
    ); // probably the wrong key
    check(
        &kafkade_store::open(
            &db,
            &the_key(),
            &app(),
            Provider::CommonCrypto,
            Repair::Refuse,
        ),
        dir.path(),
    ); // wrong provider

    let holder = hold(&db, &the_key());
    check(&open(Repair::Refuse), dir.path()); // busy
    drop(holder);

    flip_bit(&db, 1000);
    check(&open(Repair::Refuse), dir.path()); // probably damaged
    fs::remove_file(beside(&db, ".kchk")).unwrap();
    check(&open(Repair::Refuse), dir.path()); // wrong key or damage

    let hot = TempDir::new();
    library_with_hot_journal(&hot.db(), &the_key());
    check(
        &kafkade_store::open(
            &hot.db(),
            &the_key(),
            &app(),
            PROVIDER,
            Repair::AllowIfKeyCheckMatches,
        ),
        hot.path(),
    ); // needs repair

    for e in [
        OpenError::KeyCheckNewer,
        OpenError::CantWrite,
        OpenError::File(std::io::ErrorKind::PermissionDenied),
        OpenError::Database(kafkade_store::SqliteFailure::from_code(
            rusqlite::ffi::SQLITE_IOERR,
        )),
    ] {
        check(&Err(e), dir.path());
    }
}

#[test]
#[should_panic(expected = "contains the key")]
fn the_check_catches_the_key_in_hexadecimal() {
    let dir = TempDir::new();
    let hex: String = KEY_BYTES.iter().map(|b| format!("{b:02X}")).collect();
    assert_secret_free(&format!("key {hex}"), dir.path());
}

#[test]
#[should_panic(expected = "contains the path")]
fn the_check_catches_the_path() {
    let dir = TempDir::new();
    assert_secret_free(&format!("at {}", dir.db().display()), dir.path());
}

/// SQL text that must never appear in an error.
const SQL_MARKER: &str = "made_up_sql_marker_51ab";

/// A made-up set whose second step fails, with the marker in its SQL.
static FAILING: MigrationSet = MigrationSet::new(
    "test-failing",
    &[
        Migration {
            step: 1,
            name: "settings",
            sql: "CREATE TABLE setting (id INTEGER PRIMARY KEY);",
        },
        Migration {
            step: 2,
            name: "broken",
            sql: "INSERT INTO made_up_sql_marker_51ab VALUES ('made_up_sql_marker_51ab');",
        },
    ],
);

/// Fails if `error`'s text or debug output contains the key, the path or the SQL marker.
fn check_error(error: &dyn std::fmt::Debug, text: String, dir: &Path) {
    let debug = format!("{error:?}");
    for shown in [text, debug] {
        assert_secret_free(&shown, dir);
        assert!(!shown.contains(SQL_MARKER), "contains SQL text: {shown}");
    }
}

/// Spec 011, FR-009: no runner or creating error shows a path, a key, SQL text or content.
#[test]
fn no_runner_or_creating_error_shows_sql_a_path_or_the_key() {
    let dir = TempDir::new();
    let db = dir.db();

    // Creating with a step that fails: `CreateError::Migration(StoreError::StepFailed { .. })`.
    let created = kafkade_store::create(&db, &the_key(), &app(), PROVIDER, &FAILING, 2);
    let Err(error) = created else {
        panic!("the failing step must fail");
    };
    assert!(matches!(
        error,
        CreateError::Migration(StoreError::StepFailed { .. })
    ));
    check_error(&error, error.to_string(), dir.path());

    // The runner on an open library: a failed step, busy, and a refusal with its fixed reason.
    let mut library =
        kafkade_store::create(&db, &the_key(), &app(), PROVIDER, &FAILING, 1).unwrap();
    let failed = FAILING.migrate(&mut library).unwrap_err();
    assert!(matches!(failed, StoreError::StepFailed { .. }));
    check_error(&failed, failed.to_string(), dir.path());

    library
        .busy_timeout(std::time::Duration::from_millis(50))
        .unwrap();
    let other = kafkade_store::open(&db, &the_key(), &app(), PROVIDER, Repair::Refuse).unwrap();
    other.library.execute_batch("BEGIN IMMEDIATE").unwrap();
    let busy = FAILING.migrate(&mut library).unwrap_err();
    assert!(matches!(busy, StoreError::Busy { at: None }));
    check_error(&busy, busy.to_string(), dir.path());
    other.library.execute_batch("ROLLBACK").unwrap();
    drop(other);

    // The runner's own refusal, with its fixed reason (plan Revision 1).
    library.execute_batch("PRAGMA journal_mode = OFF;").unwrap();
    let refused = FAILING.migrate(&mut library).unwrap_err();
    match refused {
        StoreError::Database(failure) => assert!(failure.reason().is_some()),
        ref other => panic!("expected the runner's refusal, got {other:?}"),
    }
    check_error(&refused, refused.to_string(), dir.path());
}

/// Spec 013, FR-015: no removal result or error shows a path, a file name or the key.
#[test]
fn no_removal_result_or_error_shows_a_path_a_name_or_the_key() {
    use kafkade_store::{FolderChoice, Lease, RemoveError, RemovedName, remove};
    use std::time::Duration;

    let dir = TempDir::new();
    let db = dir.db();
    library_with_check(&db, &the_key(), &app(), Journal::Rollback);
    fs::write(dir.path().join("library.db.khdr"), b"made-up app file").unwrap();
    let lease = Lease::exclusive(&db, Duration::ZERO).unwrap();
    let removed = remove(lease, FolderChoice::RemoveIfEmpty).unwrap();
    assert_secret_free(&format!("{removed:?}"), dir.path());
    assert_secret_free(&removed.to_string(), dir.path());

    let shared = Lease::shared(&db, Duration::ZERO).unwrap();
    let refused = remove(shared, FolderChoice::Keep).unwrap_err();
    check_error(&refused, refused.to_string(), dir.path());

    for at in [
        RemovedName::Database,
        RemovedName::Log,
        RemovedName::LogIndex,
        RemovedName::Journal,
        RemovedName::KeyCheck,
        RemovedName::Leftover,
        RemovedName::LeaseFile,
    ] {
        for cause in [
            std::io::ErrorKind::PermissionDenied,
            std::io::ErrorKind::ResourceBusy,
            std::io::ErrorKind::IsADirectory,
        ] {
            let stopped = RemoveError::Stopped { at, cause };
            check_error(&stopped, stopped.to_string(), dir.path());
        }
    }
}

/// Spec 014, FR-008: no first-rows refusal shows a path, the key or SQL text, for every change and from a real step.
#[test]
fn no_first_rows_refusal_shows_sql_a_path_or_the_key() {
    let dir = TempDir::new();
    let changes = [
        FirstRowsChange::Transaction,
        FirstRowsChange::Marks,
        FirstRowsChange::TemporaryStorage,
        FirstRowsChange::Key,
    ];
    for change in changes {
        let refused = CreateError::FirstRowsRefused(change);
        check_error(&refused, refused.to_string(), dir.path());
        let wrapped = CreateWithError::<std::convert::Infallible>::Store(refused);
        check_error(&wrapped, wrapped.to_string(), dir.path());
    }

    let hex: String = KEY_BYTES.iter().rev().map(|b| format!("{b:02x}")).collect();
    let created =
        kafkade_store::create_with(&dir.db(), &the_key(), &app(), PROVIDER, &SET, 1, |tx| {
            tx.execute_batch(&format!("/* {SQL_MARKER} */ PRAGMA rekey = \"x'{hex}'\";"))
        });
    let Err(error) = created else {
        panic!("a step that changes the key must be refused");
    };
    assert!(matches!(
        error,
        CreateWithError::Store(CreateError::FirstRowsRefused(FirstRowsChange::Key))
    ));
    check_error(&error, error.to_string(), dir.path());
}

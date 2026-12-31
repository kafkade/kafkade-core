#![cfg(feature = "sqlcipher-tests")]
//! No result's text, and no debug output, contains the key or the path (spec 005, FR-005 and SC-006).

mod common;
use common::*;
use kafkade_crypt::DatabaseKey;
use kafkade_store::{Migration, MigrationSet, OpenError, Provider, Repair};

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

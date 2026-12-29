//! Creating a library: built under a temporary name, put in place in one step, then given its key check (spec 005,
//! research R6).

use crate::engine;
use crate::files::{self, CREATING, Leftover, LibraryPaths};
use crate::key;
use crate::open;
use crate::outcome::{Library, OpenError, Provider, Repair, code};
use kafkade_crypt::{AppId, DatabaseKey, KeyCheck};
use rusqlite::{Connection, OpenFlags};
use std::fs::{self, File};
use std::path::Path;
use std::time::Duration;

/// Creates a library at `path`, which names the database file, and returns it open and writable.
///
/// It refuses if the database, any of its journal files or its key check is already there, and before touching any
/// file if the database code isn't safe. The database is made under a temporary name and appears at `path` in one
/// step, complete; its key check follows. If creating stops part way, opening the path later finds no library, or a
/// complete one whose key check needs repair.
///
/// The returned connection keeps SQLite's temporary storage in memory; the app must not change that (spec 009).
pub fn create(
    path: &Path,
    key: &DatabaseKey,
    app: &AppId,
    provider: Provider,
) -> Result<Library, OpenError> {
    engine::check(provider)?;
    let files = LibraryPaths::of(path)?;
    for file in files.all() {
        if fs::symlink_metadata(file).is_ok() {
            return Err(OpenError::AlreadyExists);
        }
    }
    files::remove_leftovers(&files, &[Leftover::Creating, Leftover::CreatingJournal])?;

    let temporary = files::beside(&files.db, &format!("{CREATING}{}", files::random_suffix()?));
    if let Err(e) = make(&temporary, key, provider) {
        remove_temporary(&temporary);
        return Err(e);
    }
    stop_point("made under a temporary name")?;
    if let Err(e) = files::link_into_place(&files, &temporary, &files.db) {
        remove_temporary(&temporary);
        return Err(e);
    }
    stop_point("put in place")?;

    let check = KeyCheck::make(key, app).map_err(|_| OpenError::File(std::io::ErrorKind::Other))?;
    files::write_in_one_step(&files, &files.key_check, &check.to_bytes())?;
    stop_point("key check written")?;

    Ok(open::open(&files.db, key, app, provider, Repair::Refuse)?.library)
}

/// Makes an empty encrypted database at `temporary` with page 1 written, and syncs it to disk.
fn make(temporary: &Path, key: &DatabaseKey, provider: Provider) -> Result<(), OpenError> {
    let failed = |e: rusqlite::Error| OpenError::Database(code(&e));
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_CREATE
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(temporary, flags).map_err(failed)?;
    // `VACUUM` below builds into a temporary database (spec 009, research R1).
    engine::keep_temporary_storage_in_memory(&conn)?;
    conn.busy_timeout(Duration::ZERO).map_err(failed)?;
    key::apply(&conn, key)?;
    engine::check_provider(&conn, provider)?;
    // Writes page 1 and nothing else: no schema, and `user_version` and `application_id` stay 0 for the runner
    // (research R6, verified).
    conn.execute_batch("VACUUM;").map_err(failed)?;
    conn.close().map_err(|(_, e)| failed(e))?;
    // Opened for writing: on Windows, syncing a file needs write access (FlushFileBuffers).
    File::options().write(true).open(temporary)?.sync_all()?;
    Ok(())
}

/// Removes a temporary database and its journal. They were never a library.
fn remove_temporary(temporary: &Path) {
    let _ = fs::remove_file(temporary);
    let _ = fs::remove_file(files::beside(temporary, "-journal"));
}

#[cfg(test)]
fn stop_point(name: &'static str) -> Result<(), OpenError> {
    Ok(crate::files::tests::stop_point(name)?)
}

#[cfg(not(test))]
fn stop_point(_name: &'static str) -> Result<(), OpenError> {
    Ok(())
}

/// SC-005 and FR-010: stopped after any step, creating leaves no library, or one that opens.
#[cfg(all(test, feature = "sqlcipher-tests"))]
mod interrupted {
    use super::*;
    use crate::files::tests::{Folder, stop_at};
    use crate::outcome::KeyCheckState;

    const STEPS: [&str; 5] = [
        "made under a temporary name",
        "put in place",
        "after the temporary file",
        "after the rename",
        "key check written",
    ];

    fn app() -> AppId {
        AppId::new("test-app").unwrap()
    }

    /// Spec 008, C2 to C4: creating, stopped by a real kill at each of its steps, leaves no library or one that opens,
    /// and never the key in a file.
    #[test]
    fn a_killed_create_leaves_no_library_or_one_that_opens() {
        use kafkade_testkit::interrupt::{Interruption, Stop};
        const KEY: [u8; 32] = [7; 32];
        Interruption::new()
            .operation(|dir| {
                let key = DatabaseKey::from_bytes(&KEY);
                create(&dir.join("library.db"), &key, &app(), Provider::OpenSsl).unwrap();
            })
            .check(|dir, stop| {
                let key = DatabaseKey::from_bytes(&KEY);
                let opened = open::open(
                    &dir.join("library.db"),
                    &key,
                    &app(),
                    Provider::OpenSsl,
                    Repair::Refuse,
                );
                let before_in_place =
                    *stop == Stop::Point("made under a temporary name#1".to_owned());
                match opened {
                    Err(OpenError::NotFound) if before_in_place => Ok(()),
                    Err(_) => Err("no-library-after-it-was-put-in-place"),
                    Ok(_) if before_in_place => Err("a-library-before-it-was-put-in-place"),
                    Ok(_) => Ok(()),
                }
            })
            .secret(&KEY)
            .may_be_empty()
            .expect_points(&STEPS_IN_ORDER)
            .run(&kafkade_testkit::this_test!());
    }

    const STEPS_IN_ORDER: [&str; 5] = [
        "made under a temporary name",
        "put in place",
        "after the temporary file",
        "after the rename",
        "key check written",
    ];

    #[test]
    fn every_step_leaves_no_library_or_one_that_opens() {
        for step in STEPS {
            let folder = Folder::new();
            let db = folder.0.join("library.db");
            let key = DatabaseKey::from_bytes(&[7; 32]);
            {
                let _stop = stop_at(step);
                assert!(
                    create(&db, &key, &app(), Provider::OpenSsl).is_err(),
                    "{step}: must stop"
                );
            }
            match open::open(&db, &key, &app(), Provider::OpenSsl, Repair::Refuse) {
                Err(OpenError::NotFound) => {
                    assert!(
                        step == "made under a temporary name",
                        "{step}: the library must exist by now"
                    );
                }
                Ok(opened) => {
                    let expected = if matches!(step, "put in place" | "after the temporary file") {
                        KeyCheckState::NeedsRepair
                    } else {
                        KeyCheckState::Matches
                    };
                    assert_eq!(opened.key_check, expected, "{step}");
                }
                Err(e) => panic!("{step}: {e:?}"),
            }
            assert!(
                folder.names().iter().all(|n| !n.contains(".kchk.tmp-")),
                "{step}: a temporary key check stayed behind"
            );
            // Creating again is refused only when something of a library is there.
            let again = create(&db, &key, &app(), Provider::OpenSsl);
            if step == "made under a temporary name" {
                assert!(again.is_ok(), "{step}: {again:?}");
                assert_eq!(folder.names(), ["library.db", "library.db.kchk"], "{step}");
            } else {
                assert_eq!(again.unwrap_err(), OpenError::AlreadyExists, "{step}");
            }
        }
    }
}

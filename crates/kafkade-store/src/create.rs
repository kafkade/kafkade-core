//! Creating a library: built and migrated under a temporary name, put in place in one step, then given its key check
//! (spec 005, research R6; spec 010, research R5 and R6).

use crate::engine;
use crate::files::{self, CREATING, Leftover, LibraryPaths};
use crate::key;
use crate::open;
use crate::outcome::{
    CreateError, CreateWithError, FirstRowsChange, Library, OpenError, Provider, Repair,
    SqliteFailure,
};
use crate::runner::{self, Header};
use crate::{MigrationSet, StoreError};
use kafkade_crypt::{AppId, DatabaseKey, KeyCheck};
use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior};
use std::convert::Infallible;
use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::time::Duration;

/// Creates a library at `path`, which names the database file, migrated to `step` of `set`, and returns it open and
/// writable. Use [`MigrationSet::last_step`] to create with the whole set.
///
/// It refuses an invalid set, and a step of 0 or past the set's last, before touching any file; then unsafe database
/// code, as [`open`](crate::open) does; then any of the library's files already at the path. The database is made and
/// migrated under a temporary name, and appears at `path` in one step only once it has reached `step`; its key check
/// follows. So a library at the path has always reached its creation step: if creating stops before then, only
/// leftovers remain, which the next creation removes; if it stops after, opening says whether the key check needs
/// repair. A [`CreateError`] says what this call left at the path.
///
/// Create at one path one at a time: a creation running beside another may remove the other's temporary database,
/// which then fails with nothing created.
///
/// The returned connection keeps SQLite's temporary storage in memory; the app must not change that (spec 009).
pub fn create(
    path: &Path,
    key: &DatabaseKey,
    app: &AppId,
    provider: Provider,
    set: &MigrationSet,
    step: u32,
) -> Result<Library, CreateError> {
    build::<Infallible, fn(&Transaction<'_>) -> Result<(), Infallible>>(
        path, key, app, provider, set, step, None,
    )
    .map_err(|e| match e {
        CreateWithError::Store(e) => e,
        CreateWithError::FirstRows(never) => match never {},
    })
}

/// Creates a library as [`create`] does, with the app's first rows in it: after migrating to `step`, it runs
/// `first_rows` once, in its own transaction on the new library, and the library appears at `path` only once those
/// rows are committed (spec 014). If `first_rows` fails, its failure comes back as [`CreateWithError::FirstRows`],
/// unchanged, and nothing is at the path. If it ends the transaction itself, or changes the library's migration marks,
/// temporary storage or key, creating is refused with [`CreateError::FirstRowsRefused`], and nothing is at the path.
/// The journal format can't change: SQLite keeps it inside the transaction.
///
/// `first_rows` gets only the transaction. The store logs nothing, and formats nothing of its failure.
pub fn create_with<E>(
    path: &Path,
    key: &DatabaseKey,
    app: &AppId,
    provider: Provider,
    set: &MigrationSet,
    step: u32,
    first_rows: impl FnOnce(&Transaction<'_>) -> Result<(), E>,
) -> Result<Library, CreateWithError<E>> {
    build(path, key, app, provider, set, step, Some(first_rows))
}

/// Creating, with or without the app's first-rows step: one body for [`create`] and [`create_with`], so creating without
/// a step is exactly what it was (spec 014, FR-007).
fn build<E, F>(
    path: &Path,
    key: &DatabaseKey,
    app: &AppId,
    provider: Provider,
    set: &MigrationSet,
    step: u32,
    first_rows: Option<F>,
) -> Result<Library, CreateWithError<E>>
where
    F: FnOnce(&Transaction<'_>) -> Result<(), E>,
{
    set.check().map_err(CreateError::Migration)?;
    if step == 0 {
        return Err(CreateError::Migration(StoreError::InvalidSet {
            reason: "a library is created at step 1 or later",
        })
        .into());
    }
    if step > set.last_step() {
        return Err(CreateError::Migration(StoreError::InvalidSet {
            reason: "the requested step is past the set's last",
        })
        .into());
    }
    let not_created = CreateError::NotCreated;
    engine::check(provider).map_err(not_created)?;
    let files = LibraryPaths::of(path).map_err(not_created)?;
    for file in files.all() {
        match fs::symlink_metadata(file) {
            Ok(_) => return Err(CreateError::NotCreated(OpenError::AlreadyExists).into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(CreateError::NotCreated(e.into()).into()),
        }
    }
    files::remove_leftovers(&files, &[Leftover::Creating, Leftover::CreatingJournal])
        .map_err(|e| not_created(e.into()))?;

    let suffix = files::random_suffix().map_err(not_created)?;
    let temporary = files::beside(&files.db, &format!("{CREATING}{suffix}"));
    let mut conn = match make(&temporary, key, provider) {
        Ok(conn) => conn,
        Err(e) => {
            remove_temporary(&temporary);
            return Err(not_created(e).into());
        }
    };
    stop_point("made under a temporary name").map_err(not_created)?;
    if let Err(e) = set.migrate_to(&mut conn, step) {
        drop(conn);
        remove_temporary(&temporary);
        return Err(CreateError::Migration(e).into());
    }
    let written = match first_rows.map(|step| write_first_rows(&mut conn, step)) {
        None => None,
        Some(Ok(header)) => Some(header),
        Some(Err(e)) => {
            drop(conn);
            remove_temporary(&temporary);
            return Err(e);
        }
    };
    if let Err(e) = finish(conn, &temporary) {
        remove_temporary(&temporary);
        return Err(not_created(e).into());
    }
    if let Some(header) = written
        && !opens_with_the_key(&temporary, key, provider, header)
    {
        remove_temporary(&temporary);
        return Err(CreateError::FirstRowsRefused(FirstRowsChange::Key).into());
    }
    stop_point("migrated under a temporary name").map_err(not_created)?;

    match files::link_into_place(&files, &temporary, &files.db) {
        Ok(()) => {}
        Err(failed) if failed.in_place => {
            return Err(CreateError::PublishedWithoutKeyCheck(failed.error).into());
        }
        Err(failed) => {
            remove_temporary(&temporary);
            return Err(not_created(failed.error).into());
        }
    }
    stop_point("put in place").map_err(CreateError::PublishedWithoutKeyCheck)?;

    let check = KeyCheck::make(key, app).map_err(|_| {
        CreateError::PublishedWithoutKeyCheck(OpenError::File(io::ErrorKind::Other))
    })?;
    files::write_in_one_step(&files, &files.key_check, &check.to_bytes()).map_err(|failed| {
        if failed.in_place {
            CreateError::Published(failed.error)
        } else {
            CreateError::PublishedWithoutKeyCheck(failed.error)
        }
    })?;
    stop_point("key check written").map_err(CreateError::Published)?;

    open::open(&files.db, key, app, provider, Repair::Refuse)
        .map(|opened| opened.library)
        .map_err(|e| CreateError::Published(e).into())
}

/// Runs the app's first-rows step once, in its own transaction on the migrated temporary database, and commits it
/// (spec 014, research R1). Refuses a step that ended the transaction, changed the marks or moved temporary storage
/// to a file (row L48). Returns the header the library has with its rows. On any failure the caller removes the
/// temporary database, and the transaction, if still open, is rolled back as it drops.
fn write_first_rows<E>(
    conn: &mut Connection,
    first_rows: impl FnOnce(&Transaction<'_>) -> Result<(), E>,
) -> Result<Header, CreateWithError<E>> {
    let not_created = |e: OpenError| CreateWithError::Store(CreateError::NotCreated(e));
    let failed = |e: rusqlite::Error| not_created(OpenError::Database(SqliteFailure::of(&e)));
    let refused = |change| CreateWithError::Store(CreateError::FirstRowsRefused(change));
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(failed)?;
    let header = runner::read_header(&tx).map_err(failed)?;
    let storage = temp_store(&tx).map_err(failed)?;

    first_rows(&tx).map_err(CreateWithError::FirstRows)?;

    if tx.is_autocommit() {
        return Err(refused(FirstRowsChange::Transaction));
    }
    let after = runner::read_header(&tx).map_err(failed)?;
    if (after.mark, after.version) != (header.mark, header.version) {
        return Err(refused(FirstRowsChange::Marks));
    }
    if temp_store(&tx).map_err(failed)? != storage {
        return Err(refused(FirstRowsChange::TemporaryStorage));
    }
    stop_point("first rows written").map_err(not_created)?;
    tx.commit().map_err(failed)?;
    stop_point("first rows committed").map_err(not_created)?;
    Ok(header)
}

/// Where SQLite keeps temporary tables and indexes on this connection.
fn temp_store(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("PRAGMA temp_store", [], |row| row.get(0))
}

/// Whether the closed temporary database still opens with `key`, keyed as [`make`] keys it but without creating, and
/// has the marks it had before the first rows (spec 014, row L49): a step may have changed the key with SQLCipher's
/// rekey, which succeeds inside a transaction (research R3).
fn opens_with_the_key(
    temporary: &Path,
    key: &DatabaseKey,
    provider: Provider,
    header: Header,
) -> bool {
    let reopened = || -> Result<Header, OpenError> {
        let failed = |e: rusqlite::Error| OpenError::Database(SqliteFailure::of(&e));
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = Connection::open_with_flags(temporary, flags).map_err(failed)?;
        engine::keep_temporary_storage_in_memory(&conn)?;
        conn.busy_timeout(Duration::ZERO).map_err(failed)?;
        key::apply(&conn, key)?;
        engine::check_provider(&conn, provider)?;
        runner::read_header_snapshot(&conn).map_err(failed)
    };
    matches!(reopened(), Ok(found) if (found.mark, found.version) == (header.mark, header.version))
}

/// Makes an empty encrypted database at `temporary` with page 1 written, and returns its connection for the runner.
fn make(temporary: &Path, key: &DatabaseKey, provider: Provider) -> Result<Connection, OpenError> {
    let failed = |e: rusqlite::Error| OpenError::Database(SqliteFailure::of(&e));
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_CREATE
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(temporary, flags).map_err(failed)?;
    // `VACUUM` below, and the migrations, may build temporary databases (spec 009, research R1).
    engine::keep_temporary_storage_in_memory(&conn)?;
    conn.busy_timeout(Duration::ZERO).map_err(failed)?;
    key::apply(&conn, key)?;
    engine::check_provider(&conn, provider)?;
    // Writes page 1 and nothing else: no schema, and `user_version` and `application_id` stay 0 for the runner
    // (spec 005, research R6, verified).
    conn.execute_batch("VACUUM;").map_err(failed)?;
    Ok(conn)
}

/// Closes the migrated temporary database and syncs it to disk.
fn finish(conn: Connection, temporary: &Path) -> Result<(), OpenError> {
    conn.close()
        .map_err(|(_, e)| OpenError::Database(SqliteFailure::of(&e)))?;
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

/// Spec 011, FR-007: creating carries the runner's error through unchanged, busy included. A real busy can't happen on
/// `create`'s private temporary database, so the value is built here.
#[cfg(test)]
mod tests {
    use crate::{CreateError, StepId, StoreError};

    #[test]
    fn a_busy_migration_stays_busy_and_its_message_names_the_stage_only() {
        let at = StepId {
            set: "test-widgets",
            step: 2,
            name: "gadgets",
        };
        let error = CreateError::Migration(StoreError::Busy { at: Some(at) });
        assert!(matches!(
            &error,
            CreateError::Migration(StoreError::Busy { at: Some(found) }) if *found == at
        ));
        assert!(!error.published());
        assert_eq!(
            error.to_string(),
            "no library was created: the migration set or a step failed"
        );
    }
}

/// Spec 010, rows L23 and L24, and FR-010 to FR-013 and FR-019: creating, stopped at every step by a real kill or an
/// injected failure, leaves none of the library's files and only leftovers before it links the library into place,
/// and the library at its creation step from then on; a failure says which.
#[cfg(all(test, feature = "sqlcipher-tests"))]
mod interrupted {
    use super::*;
    use crate::files::tests::{Folder, TWO_STEPS, before_the_next_link, stop_at};
    use crate::outcome::KeyCheckState;
    use crate::{Progress, inspect};
    use kafkade_testkit::interrupt::{Interruption, Stop};

    const KEY: [u8; 32] = [7; 32];

    fn app() -> AppId {
        AppId::new("test-app").unwrap()
    }

    fn key() -> DatabaseKey {
        DatabaseKey::from_bytes(&KEY)
    }

    fn make(db: &Path) -> Result<Library, CreateError> {
        create(db, &key(), &app(), Provider::OpenSsl, &TWO_STEPS, 2)
    }

    /// Every point a creation passes, in order, as the kill test counts them.
    const POINTS: [&str; 14] = [
        "made under a temporary name#1",
        "before the commit of a step#1",
        "after the commit of a step#1",
        "before the commit of a step#2",
        "after the commit of a step#2",
        "migrated under a temporary name#1",
        "linked#1",
        "put in place#1",
        "after the temporary file#1",
        "after the rename#1",
        "key check written#1",
        "after the read-only check#1",
        "before the writable open#1",
        "after the writable open#1",
    ];

    fn position(label: &str) -> Option<usize> {
        POINTS.iter().position(|p| *p == label)
    }

    /// Every name in `dir` and its bytes, leaving out the interruption check's own `tmp` folder.
    fn contents(dir: &Path) -> Vec<(String, Vec<u8>)> {
        let mut all: Vec<(String, Vec<u8>)> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap())
            .filter(|e| e.file_name() != "tmp")
            .map(|e| {
                let bytes = fs::read(e.path()).unwrap_or_default();
                (e.file_name().to_string_lossy().into_owned(), bytes)
            })
            .collect();
        all.sort();
        all
    }

    fn names(dir: &Path) -> Vec<String> {
        contents(dir).into_iter().map(|(name, _)| name).collect()
    }

    /// What a creation stopped at the `at`-th point of `POINTS` (or finished, at `POINTS.len()`) must have left.
    fn left_as_it_should(dir: &Path, at: usize) -> Result<(), &'static str> {
        let db = dir.join("library.db");
        let paths = LibraryPaths::new(&db).unwrap();
        for name in names(dir) {
            let is_library_file = ["library.db", "library.db.kchk"].contains(&name.as_str());
            if !is_library_file && paths.leftover(name.as_ref()).is_none() {
                return Err("a-name-that-is-neither-the-library-nor-a-leftover");
            }
        }
        let linked = position("linked#1").unwrap();
        if at < linked {
            let found =
                inspect(&db, &key(), &app(), Provider::OpenSsl).map_err(|_| "cant-inspect")?;
            if found.present.any_library_file() {
                return Err("a-library-file-before-the-link");
            }
            make(&db).map_err(|_| "the-next-creation-failed")?;
            if names(dir) != ["library.db", "library.db.kchk"] {
                return Err("leftovers-after-the-next-creation");
            }
            return Ok(());
        }
        let before = contents(dir);
        match make(&db) {
            Err(CreateError::NotCreated(OpenError::AlreadyExists)) => {}
            _ => return Err("the-next-creation-wasnt-refused"),
        }
        if contents(dir) != before {
            return Err("the-refused-creation-changed-something");
        }
        let opened = open::open(&db, &key(), &app(), Provider::OpenSsl, Repair::Refuse)
            .map_err(|_| "didnt-open")?;
        if TWO_STEPS
            .progress(&opened.library)
            .map_err(|_| "no-progress")?
            != (Progress::At { step: 2, last: 2 })
        {
            return Err("not-at-the-creation-step");
        }
        let renamed = position("after the rename#1").unwrap();
        let expected = if at < renamed {
            KeyCheckState::NeedsRepair
        } else {
            KeyCheckState::Matches
        };
        if opened.key_check != expected {
            return Err("the-key-check-isnt-as-expected");
        }
        Ok(())
    }

    /// Every point a creation with first rows passes, in order: the two first-rows points come after the last step's
    /// commit and before the temporary database is closed (spec 014, research R1).
    const POINTS_WITH_ROWS: [&str; 16] = [
        "made under a temporary name#1",
        "before the commit of a step#1",
        "after the commit of a step#1",
        "before the commit of a step#2",
        "after the commit of a step#2",
        "first rows written#1",
        "first rows committed#1",
        "migrated under a temporary name#1",
        "linked#1",
        "put in place#1",
        "after the temporary file#1",
        "after the rename#1",
        "key check written#1",
        "after the read-only check#1",
        "before the writable open#1",
        "after the writable open#1",
    ];

    /// A made-up first row, in `TWO_STEPS`'s `widget` table.
    fn first_rows(tx: &Transaction<'_>) -> rusqlite::Result<()> {
        tx.execute("INSERT INTO widget (id) VALUES (7)", [])?;
        Ok(())
    }

    /// What a creation with first rows stopped anywhere must leave (spec 014, row L46): none of the library's files,
    /// only leftovers; or the library, which opens with its first row.
    fn whole_or_nothing(dir: &Path) -> Result<(), &'static str> {
        let db = dir.join("library.db");
        let paths = LibraryPaths::new(&db).unwrap();
        for name in names(dir) {
            let is_library_file = ["library.db", "library.db.kchk"].contains(&name.as_str());
            if !is_library_file && paths.leftover(name.as_ref()).is_none() {
                return Err("a-name-that-is-neither-the-library-nor-a-leftover");
            }
        }
        let found = inspect(&db, &key(), &app(), Provider::OpenSsl).map_err(|_| "cant-inspect")?;
        if !found.present.any_library_file() {
            return Ok(());
        }
        let opened = open::open(&db, &key(), &app(), Provider::OpenSsl, Repair::Refuse)
            .map_err(|_| "the-library-doesnt-open")?;
        let rows: i64 = opened
            .library
            .into_connection()
            .query_row("SELECT count(*) FROM widget WHERE id = 7", [], |row| {
                row.get(0)
            })
            .map_err(|_| "cant-read-the-first-rows")?;
        if rows != 1 {
            return Err("a-library-without-its-first-rows");
        }
        Ok(())
    }

    /// Spec 014, FR-003, FR-009 and row L46: creating with first rows, stopped by a real kill at every point,
    /// including before and after the first rows commit, leaves only leftovers or the library with its first row.
    #[test]
    fn a_killed_create_with_leaves_leftovers_or_every_first_row() {
        Interruption::new()
            .operation(|dir| {
                create_with(
                    &dir.join("library.db"),
                    &key(),
                    &app(),
                    Provider::OpenSsl,
                    &TWO_STEPS,
                    2,
                    first_rows,
                )
                .unwrap();
            })
            .check(|dir, stop| match stop {
                Stop::Point(_) | Stop::Finished => whole_or_nothing(dir),
                _ => Err("an-unexpected-stop"),
            })
            .secret(&KEY)
            .expect_points(
                &POINTS_WITH_ROWS
                    .map(|p| p.trim_end_matches(char::is_numeric).trim_end_matches('#')),
            )
            .run(&kafkade_testkit::this_test!());
    }

    /// L23 and L24: creating, stopped by a real kill at every point, including before and after each migration
    /// step's commit, leaves no library file or a library at its creation step, and never the key in a file.
    #[test]
    fn a_killed_create_leaves_only_leftovers_or_a_library_at_its_step() {
        Interruption::new()
            .operation(|dir| {
                make(&dir.join("library.db")).unwrap();
            })
            .check(|dir, stop| {
                let at = match stop {
                    Stop::Point(label) => position(label).ok_or("an-unexpected-point")?,
                    Stop::Finished => POINTS.len(),
                    _ => return Err("an-unexpected-stop"),
                };
                left_as_it_should(dir, at)
            })
            .secret(&KEY)
            .expect_points(
                &POINTS.map(|p| p.trim_end_matches(char::is_numeric).trim_end_matches('#')),
            )
            .run(&kafkade_testkit::this_test!());
    }

    /// FR-013 and research R6: a failure injected at each of creating's own stop points returns its stage, and the
    /// folder holds what that stage says.
    #[test]
    fn every_injected_failure_says_what_it_left() {
        let stages: [(&str, &str); 8] = [
            ("made under a temporary name", "not created"),
            ("migrated under a temporary name", "not created"),
            ("linked", "without key check"),
            ("put in place", "without key check"),
            ("after the temporary file", "without key check"),
            ("after the rename", "published"),
            ("key check written", "published"),
            ("after the read-only check", "published"),
        ];
        for (point, stage) in stages {
            let folder = Folder::new();
            let db = folder.0.join("library.db");
            let err = {
                let _stop = stop_at(point);
                make(&db).expect_err(point)
            };
            let got = match err {
                CreateError::NotCreated(_) => "not created",
                CreateError::PublishedWithoutKeyCheck(_) => "without key check",
                CreateError::Published(_) => "published",
                CreateError::Migration(_) => "migration",
                CreateError::FirstRowsRefused(_) => "first rows refused",
            };
            assert_eq!(got, stage, "{point}");
            assert_eq!(err.published(), stage != "not created", "{point}");
            let found = inspect(&db, &key(), &app(), Provider::OpenSsl).unwrap();
            assert_eq!(found.present.database, err.published(), "{point}");
            assert_eq!(found.present.key_check, stage == "published", "{point}");
            let at = position(&format!("{point}#1")).unwrap();
            assert_eq!(left_as_it_should(&folder.0, at), Ok(()), "{point}");
        }
    }

    /// Spec 014, T010: a failure injected at either first-rows point creates nothing, and leaves no file at all.
    #[test]
    fn an_injected_failure_at_each_first_rows_point_leaves_nothing() {
        for point in ["first rows written", "first rows committed"] {
            let folder = Folder::new();
            let db = folder.0.join("library.db");
            let err = {
                let _stop = stop_at(point);
                create_with(
                    &db,
                    &key(),
                    &app(),
                    Provider::OpenSsl,
                    &TWO_STEPS,
                    2,
                    first_rows,
                )
                .expect_err(point)
            };
            assert!(
                matches!(err, CreateWithError::Store(CreateError::NotCreated(_))),
                "{point}: {err:?}"
            );
            assert!(!err.published(), "{point}");
            assert_eq!(names(&folder.0), Vec::<String>::new(), "{point}");
        }
    }

    /// Research R6: when something else appears at the path while creating, the link is refused, this call creates
    /// nothing, and what is there is left alone.
    #[test]
    fn a_library_that_appears_while_creating_is_left_alone() {
        let folder = Folder::new();
        let db = folder.0.join("library.db");
        let other = db.clone();
        before_the_next_link(move || fs::write(&other, b"made-up other library").unwrap());
        let err = make(&db).unwrap_err();
        assert!(
            matches!(err, CreateError::NotCreated(OpenError::AlreadyExists)),
            "{err:?}"
        );
        assert_eq!(fs::read(&db).unwrap(), b"made-up other library");
        assert_eq!(folder.names(), ["library.db"]);
    }
}

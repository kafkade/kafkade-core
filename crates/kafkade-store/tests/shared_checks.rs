//! The shared checks on kafkade-store's own public calls (spec 008, FR-023, SC-002, contracts/shared-checks.md).
//!
//! In both builds, a control shows the scan can fail: an unencrypted database and its journals are found. With
//! `sqlcipher-tests`, C1 to C4 run on an encrypted library: nothing readable at rest, no key in files or text, and
//! every interruption around creating, opening, migrating and saving leaves a library that opens, or one that needs
//! repair, never one that is missing or replaced. The steps inside those calls are stopped at from this crate's unit
//! tests (`--lib interrupted`). All data is made up.

mod common;
use common::*;
use kafkade_testkit::interrupt::{self, FailureKind, Interruption};
use kafkade_testkit::scan::{Pattern, Report, Scan};
use kafkade_testkit::this_test;
use rusqlite::Connection;
use std::fs;
use std::path::Path;

const MARKER: &str = "KTKSTORESHARED01";

fn marker_files(report: &Report) -> Vec<String> {
    let mut paths: Vec<String> = report
        .findings()
        .iter()
        .filter(|f| f.pattern == Pattern::Marker(1))
        .map(|f| f.path.clone())
        .collect();
    paths.dedup();
    paths
}

fn plain_notes(db: &Path) -> Connection {
    let conn = Connection::open(db).unwrap();
    conn.execute_batch(&format!(
        "CREATE TABLE note (id INTEGER PRIMARY KEY, body TEXT NOT NULL);
         WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 40)
         INSERT INTO note (body) SELECT 'made-up note {MARKER} ' || i FROM n;"
    ))
    .unwrap();
    conn
}

/// The control: the scan finds an unencrypted database, its log and its hot journal (SC-002).
#[test]
fn an_unencrypted_database_and_its_journals_are_found() {
    let dir = TempDir::new();
    let conn = plain_notes(&dir.db());
    let report = Scan::new().marker(MARKER).root(dir.path()).run().unwrap();
    assert_eq!(marker_files(&report), ["library.db"], "{report}");
    drop(conn);

    // A log that holds a commit not yet copied into the database.
    let wal = TempDir::new();
    {
        let conn = Connection::open(wal.db()).unwrap();
        conn.execute_batch("PRAGMA journal_mode = WAL; CREATE TABLE note (body TEXT);")
            .unwrap();
    }
    let writer = Connection::open(wal.db()).unwrap();
    writer
        .execute_batch(&format!(
            "PRAGMA wal_autocheckpoint = 0; INSERT INTO note VALUES ('made-up {MARKER}');"
        ))
        .unwrap();
    assert!(beside(&wal.db(), "-wal").exists());
    let report = Scan::new().marker(MARKER).root(wal.path()).run().unwrap();
    assert_eq!(marker_files(&report), ["library.db-wal"], "{report}");
    drop(writer);

    // A hot journal holding the pages it saved, copied in the middle of a transaction.
    let work = TempDir::new();
    let source = plain_notes(&work.db());
    source
        .execute_batch(
            "PRAGMA cache_size = 2; BEGIN;
             UPDATE note SET body = printf('%.400c', 'x');
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 500)
             INSERT INTO note (body) SELECT printf('%.400c', 'y') FROM n;",
        )
        .unwrap();
    let hot = TempDir::new();
    fs::copy(work.db(), hot.db()).unwrap();
    fs::copy(
        beside(&work.db(), "-journal"),
        beside(&hot.db(), "-journal"),
    )
    .unwrap();
    source.execute_batch("ROLLBACK;").unwrap();
    assert!(fs::metadata(beside(&hot.db(), "-journal")).unwrap().len() > 0);
    let report = Scan::new().marker(MARKER).root(hot.path()).run().unwrap();
    assert!(
        marker_files(&report).contains(&"library.db-journal".to_owned()),
        "{report}"
    );
}

/// The control for interruptions: writing an unencrypted database fails by the scan at every stop.
#[test]
fn an_interrupted_unencrypted_write_fails_by_the_scan() {
    let failure = Interruption::new()
        .operation(|dir| {
            let mut conn = Connection::open(dir.join("library.db")).unwrap();
            conn.progress_handler(
                1,
                Some(|| {
                    interrupt::tick();
                    false
                }),
            )
            .unwrap();
            conn.execute_batch(&format!(
                "CREATE TABLE note (body TEXT); INSERT INTO note VALUES ('made-up {MARKER}');"
            ))
            .unwrap();
        })
        .marker(MARKER)
        .may_be_empty()
        .expect_ticks()
        .try_run(&this_test!())
        .unwrap_err();
    failure.discard_folder();
    assert!(matches!(failure.kind, FailureKind::Scan(_)), "{failure}");
}

#[cfg(feature = "sqlcipher-tests")]
mod encrypted {
    use super::*;
    use kafkade_store::{Migration, MigrationSet, OpenError, Progress, Provider, Repair};
    use kafkade_testkit::interrupt::Stop;
    use kafkade_testkit::secrecy;

    const KEY: [u8; 32] = *b"made-up key, never a real one 02";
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
            sql: "CREATE TABLE tag (id INTEGER PRIMARY KEY, note INTEGER NOT NULL, name TEXT NOT NULL);",
        },
    ];
    static SET: MigrationSet = MigrationSet::new("made-up-notes", STEPS);

    fn the_key() -> kafkade_crypt::DatabaseKey {
        kafkade_crypt::DatabaseKey::from_bytes(&KEY)
    }

    /// Creates at step 1, so the checks that migrate still have step 2 to run (spec 010, T022).
    fn create(dir: &Path) -> kafkade_store::Library {
        kafkade_store::create(
            &dir.join("library.db"),
            &the_key(),
            &app(),
            PROVIDER,
            &SET,
            1,
        )
        .unwrap()
    }

    fn open(dir: &Path, repair: Repair) -> Result<kafkade_store::Opened, OpenError> {
        kafkade_store::open(
            &dir.join("library.db"),
            &the_key(),
            &app(),
            PROVIDER,
            repair,
        )
    }

    fn ticking(conn: &mut Connection) {
        conn.progress_handler(
            1,
            Some(|| {
                interrupt::tick();
                false
            }),
        )
        .unwrap();
    }

    fn save_notes(conn: &Connection, from: u32, to: u32) {
        conn.execute_batch(&format!(
            "WITH RECURSIVE n(i) AS (SELECT {from} UNION ALL SELECT i + 1 FROM n WHERE i < {to})
             INSERT INTO note (body) SELECT 'made-up note {MARKER} ' || i FROM n;"
        ))
        .unwrap();
    }

    fn notes(conn: &Connection) -> Result<i64, &'static str> {
        conn.query_row("SELECT count(*) FROM note", [], |r| r.get(0))
            .map_err(|_| "cant-read")
    }

    fn scan(dir: &Path) -> Report {
        Scan::new()
            .marker(MARKER)
            .secret(&KEY)
            .root(dir)
            .run()
            .unwrap()
    }

    /// C1 and C2: an encrypted library with notes, in the middle of a write, holds nothing readable in its database,
    /// journal or key check, and no key.
    #[test]
    fn nothing_is_readable_beside_a_library_with_a_hot_journal() {
        let work = TempDir::new();
        let mut library = create(work.path());
        SET.migrate(&mut library).unwrap();
        save_notes(&library, 1, 40);
        library
            .execute_batch(
                "PRAGMA cache_size = 2; BEGIN;
                 UPDATE note SET body = printf('%.400c', 'x');
                 WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 500)
                 INSERT INTO note (body) SELECT printf('%.400c', 'y') FROM n;",
            )
            .unwrap();
        let dir = TempDir::new();
        for suffix in ["", "-journal", ".kchk"] {
            let from = beside(&work.db(), suffix);
            assert!(fs::metadata(&from).unwrap().len() > 0, "{suffix}");
            fs::copy(from, beside(&dir.db(), suffix)).unwrap();
        }
        library.execute_batch("ROLLBACK;").unwrap();
        let report = scan(dir.path());
        assert!(report.passed(), "{report}");
        assert_eq!(report.roots()[0].files, 3);
    }

    /// C1 and C2: the same in WAL mode, with the commit only in the log and the log's index beside it.
    #[test]
    fn nothing_is_readable_beside_a_library_in_wal_mode() {
        let dir = TempDir::new();
        let mut library = create(dir.path());
        let mode: String = library
            .query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
        SET.migrate(&mut library).unwrap();
        library
            .execute_batch("PRAGMA wal_autocheckpoint = 0;")
            .unwrap();
        save_notes(&library, 1, 40);
        for suffix in ["", "-wal", "-shm", ".kchk"] {
            assert!(beside(&dir.db(), suffix).exists(), "{suffix}");
        }
        let report = scan(dir.path());
        assert!(report.passed(), "{report}");
        drop(library);
    }

    /// C2: no error's text, from any result the store gives, holds the key or the marker.
    #[test]
    fn no_error_text_holds_the_key() {
        let dir = TempDir::new();
        let mut texts = Vec::new();
        let mut keep = |e: &dyn std::fmt::Debug, shown: String| {
            texts.push(shown);
            texts.push(format!("{e:?}"));
        };
        let missing = open(dir.path(), Repair::Refuse).unwrap_err();
        keep(&missing, missing.to_string());
        let mut library = create(dir.path());
        let again =
            kafkade_store::create(&dir.db(), &the_key(), &app(), PROVIDER, &SET, 1).unwrap_err();
        keep(&again, again.to_string());
        SET.migrate(&mut library).unwrap();
        save_notes(&library, 1, 5);
        static OTHER: MigrationSet = MigrationSet::new(
            "made-up-other",
            &[Migration {
                step: 1,
                name: "other",
                sql: "CREATE TABLE other (x);",
            }],
        );
        let another = OTHER.migrate(&mut library).unwrap_err();
        keep(&another, another.to_string());
        static BROKEN_STEPS: &[Migration] = &[
            Migration {
                step: 1,
                name: "notes",
                sql: "CREATE TABLE note (id INTEGER PRIMARY KEY, body TEXT NOT NULL);",
            },
            Migration {
                step: 2,
                name: "tags",
                sql: "CREATE TABLE tag (id INTEGER PRIMARY KEY, note INTEGER NOT NULL, name TEXT NOT NULL);",
            },
            Migration {
                step: 3,
                name: "broken",
                sql: "INSERT INTO no_such_table VALUES ('made-up KTKSTORESHARED01');",
            },
        ];
        static BROKEN: MigrationSet = MigrationSet::new("made-up-notes", BROKEN_STEPS);
        let broken = BROKEN.migrate(&mut library).unwrap_err();
        keep(&broken, broken.to_string());
        drop(library);
        let wrong = kafkade_store::open(
            &dir.db(),
            &kafkade_crypt::DatabaseKey::from_bytes(&[1; 32]),
            &app(),
            PROVIDER,
            Repair::Refuse,
        )
        .unwrap_err();
        keep(&wrong, wrong.to_string());
        let all: Vec<&str> = texts.iter().map(String::as_str).collect();
        assert_eq!(secrecy::check(&all, &[&KEY]), Ok(()));
        // The broken step's SQL holds the marker; an error names the step, never its SQL or the content.
        for text in &texts {
            assert!(!text.to_ascii_uppercase().contains(MARKER), "{text}");
        }
    }

    /// C3 and C4 around the public `create`: before the call nothing is there, after it a library opens.
    #[test]
    fn an_interrupted_create_leaves_nothing_or_a_library() {
        Interruption::new()
            .operation(|dir| {
                interrupt::point("before create");
                drop(create(dir));
                interrupt::point("after create");
            })
            .check(|dir, stop| match (stop, open(dir, Repair::Refuse)) {
                (Stop::Point(p), Err(OpenError::NotFound)) if p == "before create#1" => Ok(()),
                (Stop::Point(p), _) if p == "before create#1" => Err("a-library-before-create"),
                (_, Ok(_)) => Ok(()),
                _ => Err("no-library-after-create"),
            })
            .marker(MARKER)
            .secret(&KEY)
            .may_be_empty()
            .expect_points(&["before create", "after create"])
            .run(&this_test!());
    }

    fn library_with_notes(dir: &Path) {
        let mut library = create(dir);
        SET.migrate(&mut library).unwrap();
        save_notes(&library, 1, 40);
    }

    /// C3 and C4 around the public `open`: the library opens, with its notes, after every stop.
    #[test]
    fn an_interrupted_open_leaves_the_library() {
        Interruption::new()
            .setup(library_with_notes)
            .operation(|dir| {
                interrupt::point("before open");
                let mut library = open(dir, Repair::Refuse).unwrap().library;
                ticking(&mut library);
                assert_eq!(notes(&library), Ok(40));
                interrupt::point("after open");
            })
            .check(|dir, _| {
                let opened = open(dir, Repair::Refuse).map_err(|_| "didnt-open")?;
                if notes(&opened.library)? == 40 {
                    Ok(())
                } else {
                    Err("notes-changed")
                }
            })
            .marker(MARKER)
            .secret(&KEY)
            .witness("library.db")
            .expect_points(&["before open", "after open"])
            .expect_ticks()
            .run(&this_test!());
    }

    /// C3 and C4 around the public migration runner, ticking inside it on the connection this test holds.
    #[test]
    fn an_interrupted_migration_is_at_a_whole_step() {
        Interruption::new()
            .setup(|dir| drop(create(dir)))
            .operation(|dir| {
                let mut conn = open(dir, Repair::Refuse).unwrap().library.into_connection();
                ticking(&mut conn);
                interrupt::point("before migrate");
                SET.migrate(&mut conn).unwrap();
                interrupt::point("after migrate");
            })
            .check(|dir, _| {
                let opened = open(dir, Repair::AllowIfKeyCheckMatches).map_err(|_| "didnt-open")?;
                let conn = opened.library;
                let has = |name: &str| -> Result<bool, &'static str> {
                    conn.query_row(
                        "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE name = ?1)",
                        [name],
                        |r| r.get(0),
                    )
                    .map_err(|_| "cant-read")
                };
                let expected = match SET.progress(&conn).map_err(|_| "no-progress")? {
                    Progress::Empty => (false, false),
                    Progress::At { step: 1, .. } => (true, false),
                    Progress::At { step: 2, .. } => (true, true),
                    Progress::At { .. } => return Err("unknown-step"),
                };
                if (has("note")?, has("tag")?) == expected {
                    Ok(())
                } else {
                    Err("tables-dont-match-the-step")
                }
            })
            .marker(MARKER)
            .secret(&KEY)
            .witness("library.db")
            .expect_points(&["before migrate", "after migrate"])
            .expect_ticks()
            .run(&this_test!());
    }

    /// C3 and C4 for one save: stopped around its commit and at seeded ticks, the library opens, after a repair if
    /// needed, with the notes from before the save or after it, never part of it.
    #[test]
    fn an_interrupted_save_is_all_or_nothing() {
        Interruption::new()
            .setup(library_with_notes)
            .operation(|dir| {
                let mut library = open(dir, Repair::Refuse).unwrap().library;
                library.execute_batch("PRAGMA cache_size = 2;").unwrap();
                ticking(&mut library);
                library.execute_batch("BEGIN;").unwrap();
                save_notes(&library, 41, 400);
                interrupt::point("before the commit");
                library.execute_batch("COMMIT;").unwrap();
                interrupt::point("after the commit");
            })
            .check(|dir, _| {
                let opened = open(dir, Repair::AllowIfKeyCheckMatches).map_err(|e| match e {
                    OpenError::NotFound => "not-found",
                    _ => "didnt-open",
                })?;
                match notes(&opened.library)? {
                    40 | 400 => Ok(()),
                    _ => Err("part-of-a-save"),
                }
            })
            .marker(MARKER)
            .secret(&KEY)
            .witness("library.db")
            .expect_points(&["before the commit", "after the commit"])
            .expect_ticks()
            .run(&this_test!());
    }
}

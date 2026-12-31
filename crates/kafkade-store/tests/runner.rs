//! Tests for the runner, on plain SQLite or, with `--features sqlcipher-tests`, on an encrypted
//! SQLCipher database. All data here is made up.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::Duration;

use kafkade_store::{ErrorCategory, Migration, MigrationSet, Progress, StepId, StoreError};
use rusqlite::{Connection, OpenFlags};

// ---------------------------------------------------------------------------------------------
// Helpers

const fn step(step: u32, name: &'static str, sql: &'static str) -> Migration {
    Migration { step, name, sql }
}

static A_STEPS: &[Migration] = &[
    step(
        1,
        "counter",
        "CREATE TABLE counter (step INTEGER NOT NULL); INSERT INTO counter VALUES (1);",
    ),
    step(
        2,
        "widgets",
        "CREATE TABLE widget (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE); INSERT INTO counter VALUES (2);",
    ),
    step(
        3,
        "colour",
        "ALTER TABLE widget ADD COLUMN colour TEXT; INSERT INTO counter VALUES (3);",
    ),
    step(
        4,
        "colour_index",
        "CREATE INDEX widget_colour ON widget (colour); INSERT INTO counter VALUES (4);",
    ),
    step(
        5,
        "gadgets",
        "CREATE TABLE gadget (id INTEGER PRIMARY KEY); INSERT INTO counter VALUES (5);",
    ),
];
static A: MigrationSet = MigrationSet::new("example-a", A_STEPS);
static A_FIRST_THREE: MigrationSet = MigrationSet::new("example-a", A_STEPS.split_at(3).0);

static B_STEPS: &[Migration] = &[
    step(
        1,
        "sprockets",
        "CREATE TABLE sprocket (id INTEGER PRIMARY KEY);",
    ),
    step(
        2,
        "sprocket_size",
        "ALTER TABLE sprocket ADD COLUMN size INTEGER;",
    ),
];
static B: MigrationSet = MigrationSet::new("example-b", B_STEPS);

const MARKER: &str = "made-up-marker-7f3a";

static A_FAILING_AT_4: &[Migration] = &[
    A_STEPS[0],
    A_STEPS[1],
    A_STEPS[2],
    step(
        4,
        "duplicate_widget",
        "INSERT INTO widget (name) VALUES ('made-up-marker-7f3a'); INSERT INTO widget (name) VALUES ('made-up-marker-7f3a');",
    ),
    A_STEPS[4],
];
static A_FAILING: MigrationSet = MigrationSet::new("example-a", A_FAILING_AT_4);

static FIRST_FAILS: MigrationSet = MigrationSet::new(
    "example-c",
    &[step(
        1,
        "broken",
        "CREATE TABLE ok (x); INSERT INTO missing VALUES (1);",
    )],
);

static EMPTY_SET: MigrationSet = MigrationSet::new("example-empty", &[]);

const TEST_KEY: &str = "made-up test passphrase";

/// A database file in the temporary folder, deleted with everything SQLite made beside it.
struct TempDb {
    path: PathBuf,
}

impl TempDb {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "kafkade-store-test-{}-{}.db",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let db = Self { path };
        db.remove_files();
        db
    }

    fn open(&self) -> Connection {
        let conn = Connection::open(&self.path).unwrap();
        unlock(&conn);
        conn
    }

    fn open_read_only(&self) -> Connection {
        let conn =
            Connection::open_with_flags(&self.path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        unlock(&conn);
        conn
    }

    fn remove_files(&self) {
        for suffix in ["", "-journal", "-wal", "-shm"] {
            let mut name = self.path.clone().into_os_string();
            name.push(suffix);
            let _ = std::fs::remove_file(name);
        }
    }
}

impl Drop for TempDb {
    fn drop(&mut self) {
        self.remove_files();
    }
}

#[cfg(feature = "sqlcipher-tests")]
fn unlock(conn: &Connection) {
    conn.pragma_update(None, "key", TEST_KEY).unwrap();
}

#[cfg(not(feature = "sqlcipher-tests"))]
fn unlock(_conn: &Connection) {
    let _ = TEST_KEY;
}

/// Everything a refusal must leave alone: both header values, the schema and the rows.
#[derive(Debug, PartialEq)]
struct Snapshot {
    application_id: i32,
    user_version: i32,
    schema: Vec<String>,
    rows: Vec<String>,
}

fn snapshot(conn: &Connection) -> Snapshot {
    let (application_id, user_version) = header(conn);
    let mut stmt = conn
        .prepare("SELECT type || ' ' || name FROM sqlite_schema ORDER BY 1")
        .unwrap();
    let schema = stmt
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let rows = all_rows(conn);
    Snapshot {
        application_id,
        user_version,
        schema,
        rows,
    }
}

/// Every row of every table in the main database, as text.
fn all_rows(conn: &Connection) -> Vec<String> {
    let mut stmt = conn
        .prepare("SELECT name FROM main.sqlite_schema WHERE type = 'table' ORDER BY name")
        .unwrap();
    let tables: Vec<String> = stmt
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let mut out = Vec::new();
    for table in tables {
        let mut stmt = conn
            .prepare(&format!("SELECT * FROM main.\"{table}\""))
            .unwrap();
        let columns = stmt.column_count();
        let mut rows = stmt.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            let values: Vec<String> = (0..columns)
                .map(|i| format!("{:?}", row.get_ref(i).unwrap()))
                .collect();
            out.push(format!("{table}: {}", values.join(", ")));
        }
    }
    out
}

fn header(conn: &Connection) -> (i32, i32) {
    let application_id = conn
        .query_row("PRAGMA application_id", [], |r| r.get(0))
        .unwrap();
    let user_version = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    (application_id, user_version)
}

fn counter_rows(conn: &Connection) -> Vec<i64> {
    let mut stmt = conn
        .prepare("SELECT step FROM counter ORDER BY rowid")
        .unwrap();
    stmt.query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn busy_timeout(conn: &Connection) -> i64 {
    conn.query_row("PRAGMA busy_timeout", [], |r| r.get(0))
        .unwrap()
}

/// Runs every way of using a set against a fresh copy of the same state, and checks each one
/// refuses with the expected error and changes nothing.
fn assert_refused(
    prepare: impl Fn(&Connection),
    set: &MigrationSet,
    expected: fn(&StoreError) -> bool,
) {
    let db = TempDb::new();
    let mut conn = db.open();
    prepare(&conn);
    let before = snapshot(&conn);
    let results = [
        set.progress(&conn).map(|_| ()),
        set.migrate(&mut conn).map(|_| ()),
        set.migrate_to(&mut conn, 1.min(set_last(set))).map(|_| ()),
    ];
    for result in results {
        let error = result.expect_err("should be refused");
        assert!(expected(&error), "unexpected error: {error:?}");
    }
    assert_eq!(snapshot(&conn), before);
}

fn set_last(set: &MigrationSet) -> u32 {
    set.fingerprints().last().map_or(0, |&(step, _)| step)
}

// ---------------------------------------------------------------------------------------------
// The engine under test

#[test]
fn the_encrypted_run_really_uses_sqlcipher() {
    let conn = Connection::open_in_memory().unwrap();
    let version: Option<String> = conn
        .query_row("PRAGMA cipher_version", [], |r| r.get(0))
        .ok();
    assert_eq!(
        version.is_some_and(|v| !v.is_empty()),
        cfg!(feature = "sqlcipher-tests")
    );
}

#[cfg(feature = "sqlcipher-tests")]
#[test]
fn an_encrypted_database_cant_be_read_with_another_key() {
    let db = TempDb::new();
    A.migrate(&mut db.open()).unwrap();
    let conn = Connection::open(&db.path).unwrap();
    conn.pragma_update(None, "key", "another made-up passphrase")
        .unwrap();
    assert!(A.progress(&conn).is_err());
}

// ---------------------------------------------------------------------------------------------
// States from data-model.md

#[test]
fn an_empty_database_gets_every_step_in_order() {
    let db = TempDb::new();
    let mut conn = db.open();
    assert_eq!(A.progress(&conn).unwrap(), Progress::Empty);
    assert_eq!(
        A.migrate(&mut conn).unwrap(),
        Progress::At { step: 5, last: 5 }
    );
    assert_eq!(counter_rows(&conn), [1, 2, 3, 4, 5]);
    let (application_id, user_version) = header(&conn);
    assert!(
        application_id < 0,
        "example-a's mark has its top bit set, and must survive"
    );
    assert_eq!(user_version, 5);
    drop(conn);
    assert_eq!(
        A.progress(&db.open()).unwrap(),
        Progress::At { step: 5, last: 5 }
    );
}

#[test]
fn a_database_behind_gets_only_the_missing_steps() {
    let db = TempDb::new();
    let mut conn = db.open();
    A.migrate_to(&mut conn, 3).unwrap();
    assert_eq!(
        A.progress(&conn).unwrap(),
        Progress::At { step: 3, last: 5 }
    );
    assert_eq!(
        A.migrate(&mut conn).unwrap(),
        Progress::At { step: 5, last: 5 }
    );
    assert_eq!(counter_rows(&conn), [1, 2, 3, 4, 5]);
}

#[test]
fn a_current_database_is_left_alone() {
    let db = TempDb::new();
    let mut conn = db.open();
    A.migrate(&mut conn).unwrap();
    let before = snapshot(&conn);
    assert_eq!(
        A.migrate(&mut conn).unwrap(),
        Progress::At { step: 5, last: 5 }
    );
    assert_eq!(snapshot(&conn), before);
}

#[test]
fn a_database_ahead_of_the_app_is_refused() {
    assert_refused(
        |conn| {
            let mut conn = Connection::open(conn.path().unwrap()).unwrap();
            unlock(&conn);
            A.migrate(&mut conn).unwrap();
        },
        &A_FIRST_THREE,
        |e| matches!(e, StoreError::Ahead { found: 5, known: 3 }),
    );
}

#[test]
fn another_sets_database_is_refused() {
    assert_refused(
        |conn| {
            let mut conn = Connection::open(conn.path().unwrap()).unwrap();
            unlock(&conn);
            A.migrate(&mut conn).unwrap();
        },
        &B,
        |e| matches!(e, StoreError::AnotherSet),
    );
}

#[test]
fn an_unmarked_database_with_tables_is_refused() {
    assert_refused(
        |conn| conn.execute_batch("CREATE TABLE legacy (x);").unwrap(),
        &A,
        |e| matches!(e, StoreError::UnmarkedNotEmpty),
    );
}

#[test]
fn an_unmarked_database_with_only_a_view_is_refused() {
    assert_refused(
        |conn| {
            conn.execute_batch("CREATE VIEW legacy AS SELECT 1;")
                .unwrap()
        },
        &A,
        |e| matches!(e, StoreError::UnmarkedNotEmpty),
    );
}

#[test]
fn an_unmarked_numbered_database_is_refused() {
    assert_refused(
        |conn| conn.execute_batch("PRAGMA user_version = 3;").unwrap(),
        &A,
        |e| matches!(e, StoreError::UnmarkedNumbered { found: 3 }),
    );
}

#[test]
fn temp_objects_and_attached_databases_dont_count() {
    let db = TempDb::new();
    let mut conn = db.open();
    conn.execute_batch(
        "CREATE TEMP TABLE scratch (x);
         ATTACH DATABASE ':memory:' AS other;
         CREATE TABLE other.thing (x);
         PRAGMA other.user_version = 9;
         PRAGMA other.application_id = 77;",
    )
    .unwrap();
    assert_eq!(A.progress(&conn).unwrap(), Progress::Empty);
    assert_eq!(
        A.migrate(&mut conn).unwrap(),
        Progress::At { step: 5, last: 5 }
    );
}

#[test]
fn tables_named_like_pragmas_cant_fake_the_header() {
    let db = TempDb::new();
    let mut conn = db.open();
    A.migrate_to(&mut conn, 2).unwrap();
    conn.execute_batch(
        "CREATE TEMP TABLE pragma_user_version (user_version INTEGER);
         INSERT INTO pragma_user_version VALUES (0);
         CREATE TEMP TABLE pragma_application_id (application_id INTEGER);
         INSERT INTO pragma_application_id VALUES (0);",
    )
    .unwrap();
    assert_eq!(
        A.progress(&conn).unwrap(),
        Progress::At { step: 2, last: 5 }
    );
    assert_eq!(
        A.migrate(&mut conn).unwrap(),
        Progress::At { step: 5, last: 5 }
    );
    assert_eq!(counter_rows(&conn), [1, 2, 3, 4, 5]);
}

// ---------------------------------------------------------------------------------------------
// Failing steps

#[test]
fn a_failing_step_leaves_the_state_after_the_step_before() {
    let db = TempDb::new();
    let mut conn = db.open();
    A_FAILING.migrate_to(&mut conn, 3).unwrap();
    let before = snapshot(&conn);
    let error = A_FAILING.migrate(&mut conn).unwrap_err();
    assert!(matches!(
        error,
        StoreError::StepFailed {
            at: StepId {
                set: "example-a",
                step: 4,
                name: "duplicate_widget",
            },
            ..
        }
    ));
    assert_eq!(snapshot(&conn), before);
    assert_eq!(
        snapshot(&db.open()),
        before,
        "as another connection sees it"
    );
    assert_eq!(
        A_FAILING.progress(&conn).unwrap(),
        Progress::At { step: 3, last: 5 }
    );
}

#[test]
fn a_failure_never_shows_the_databases_contents() {
    let db = TempDb::new();
    let error = A_FAILING.migrate(&mut db.open()).unwrap_err();
    // No source: the error holds SQLite's code and category only (spec 011, FR-009).
    assert!(std::error::Error::source(&error).is_none());
    let texts = [error.to_string(), format!("{error:?}")];
    assert!(texts[0].contains("example-a") && texts[0].contains("step 4"));
    for text in texts {
        assert!(!text.contains(MARKER), "contents leaked: {text}");
    }
}

#[test]
fn a_failing_first_step_leaves_the_file_unmarked() {
    let db = TempDb::new();
    let mut conn = db.open();
    let error = FIRST_FAILS.migrate(&mut conn).unwrap_err();
    assert!(matches!(
        error,
        StoreError::StepFailed {
            at: StepId { step: 1, .. },
            ..
        }
    ));
    assert_eq!(header(&conn), (0, 0));
    assert_eq!(FIRST_FAILS.progress(&conn).unwrap(), Progress::Empty);
}

#[test]
fn a_constraint_that_fails_at_commit_fails_the_step() {
    static DEFERRED: MigrationSet = MigrationSet::new(
        "example-d",
        &[step(
            1,
            "orphan",
            "CREATE TABLE parent (id INTEGER PRIMARY KEY);
             CREATE TABLE child (parent INTEGER REFERENCES parent (id) DEFERRABLE INITIALLY DEFERRED);
             INSERT INTO child VALUES (42);",
        )],
    );
    let db = TempDb::new();
    let mut conn = db.open();
    conn.pragma_update(None, "foreign_keys", true).unwrap();
    let error = DEFERRED.migrate(&mut conn).unwrap_err();
    assert!(matches!(
        error,
        StoreError::StepFailed {
            at: StepId { step: 1, .. },
            ..
        }
    ));
    assert_eq!(DEFERRED.progress(&conn).unwrap(), Progress::Empty);
}

#[test]
fn a_step_cant_commit_part_of_itself() {
    static COMMITS: MigrationSet = MigrationSet::new(
        "example-e",
        &[step(
            1,
            "early_commit",
            "CREATE TABLE first (x); -- a comment\n /* and another */ COMMIT; CREATE TABLE second (x);",
        )],
    );
    let db = TempDb::new();
    let mut conn = db.open();
    let error = COMMITS.migrate(&mut conn).unwrap_err();
    assert!(matches!(
        error,
        StoreError::StepFailed {
            at: StepId { step: 1, .. },
            ..
        }
    ));
    assert_eq!(snapshot(&conn).schema, Vec::<String>::new());
    assert_eq!(header(&conn), (0, 0));
}

#[test]
fn a_hidden_commit_is_still_caught() {
    static STRAY_SEMICOLON: MigrationSet = MigrationSet::new(
        "example-i",
        &[step(
            1,
            "stray",
            "CREATE TABLE first (x); ;COMMIT; INSERT INTO missing VALUES (1);",
        )],
    );
    static BYTE_ORDER_MARK: MigrationSet = MigrationSet::new(
        "example-j",
        &[step(
            1,
            "bom",
            "CREATE TABLE first (x);\u{feff}COMMIT; INSERT INTO missing VALUES (1);",
        )],
    );
    for set in [&STRAY_SEMICOLON, &BYTE_ORDER_MARK] {
        let db = TempDb::new();
        let mut conn = db.open();
        assert!(matches!(
            set.migrate(&mut conn).unwrap_err(),
            StoreError::StepFailed {
                at: StepId { step: 1, .. },
                ..
            }
        ));
        assert_eq!(
            snapshot(&db.open()),
            snapshot(&TempDb::new().open()),
            "nothing kept"
        );
    }
}

#[test]
fn a_step_may_return_rows() {
    static RETURNS_ROWS: MigrationSet = MigrationSet::new(
        "example-k",
        &[step(
            1,
            "rows",
            "CREATE TABLE gizmo (id INTEGER PRIMARY KEY, name TEXT);
             INSERT INTO gizmo (name) VALUES ('one'), ('two') RETURNING id;
             SELECT count(*) FROM gizmo;",
        )],
    );
    let db = TempDb::new();
    let mut conn = db.open();
    assert_eq!(
        RETURNS_ROWS.migrate(&mut conn).unwrap(),
        Progress::At { step: 1, last: 1 }
    );
    assert_eq!(all_rows(&conn).len(), 2);
}

#[test]
fn a_step_cant_turn_off_the_journal() {
    static JOURNAL_OFF: &[Migration] = &[
        A_STEPS[0],
        step(
            2,
            "journal_off",
            "PRAGMA main.journal_mode = OFF; INSERT INTO counter VALUES (99); SELECT * FROM missing;",
        ),
    ];
    static SET: MigrationSet = MigrationSet::new("example-l", JOURNAL_OFF);
    let db = TempDb::new();
    let mut conn = db.open();
    SET.migrate_to(&mut conn, 1).unwrap();
    let before = snapshot(&conn);
    assert!(matches!(
        SET.migrate(&mut conn).unwrap_err(),
        StoreError::StepFailed {
            at: StepId { step: 2, .. },
            ..
        }
    ));
    assert_eq!(snapshot(&db.open()), before);
}

#[test]
fn a_step_cant_use_pragma() {
    static USES_PRAGMA: MigrationSet = MigrationSet::new(
        "example-m",
        &[step(
            1,
            "pragma",
            "CREATE TABLE t (x); /* note */ pragma main.cache_size = 100;",
        )],
    );
    let db = TempDb::new();
    let mut conn = db.open();
    assert!(matches!(
        USES_PRAGMA.migrate(&mut conn).unwrap_err(),
        StoreError::StepFailed {
            at: StepId { step: 1, .. },
            ..
        }
    ));
    assert_eq!(snapshot(&conn), snapshot(&TempDb::new().open()));
}

#[test]
fn a_refused_pragma_doesnt_change_the_connection() {
    static IGNORES_CHECKS: MigrationSet = MigrationSet::new(
        "example-n",
        &[step(
            1,
            "ignore_checks",
            "CREATE TABLE t (x CHECK (x > 0)); PRAGMA ignore_check_constraints = ON;",
        )],
    );
    let db = TempDb::new();
    let mut conn = db.open();
    assert!(matches!(
        IGNORES_CHECKS.migrate(&mut conn).unwrap_err(),
        StoreError::StepFailed {
            at: StepId { step: 1, .. },
            ..
        }
    ));
    let ignored: bool = conn
        .query_row("PRAGMA ignore_check_constraints", [], |r| r.get(0))
        .unwrap();
    assert!(!ignored);
}

#[test]
fn a_connection_without_a_journal_is_refused() {
    let db = TempDb::new();
    let mut conn = db.open();
    let mode: String = conn
        .query_row("PRAGMA journal_mode = OFF", [], |r| r.get(0))
        .unwrap();
    assert_eq!(mode.to_ascii_lowercase(), "off");
    assert!(matches!(
        A.migrate(&mut conn).unwrap_err(),
        StoreError::Database(_)
    ));
    assert_eq!(snapshot(&conn), snapshot(&TempDb::new().open()));
}

#[test]
fn a_step_cant_attach_or_remark_the_file() {
    static ATTACHES: MigrationSet = MigrationSet::new(
        "example-f",
        &[step(
            1,
            "attach",
            "ATTACH DATABASE ':memory:' AS elsewhere;",
        )],
    );
    static REMARKS: MigrationSet = MigrationSet::new(
        "example-g",
        &[step(
            1,
            "remark",
            "CREATE TABLE t (x); PRAGMA application_id = 5;",
        )],
    );
    for set in [&ATTACHES, &REMARKS] {
        let db = TempDb::new();
        let mut conn = db.open();
        assert!(matches!(
            set.migrate(&mut conn).unwrap_err(),
            StoreError::StepFailed {
                at: StepId { step: 1, .. },
                ..
            }
        ));
        assert_eq!(header(&conn), (0, 0));
        assert_eq!(set.progress(&conn).unwrap(), Progress::Empty);
    }
}

// ---------------------------------------------------------------------------------------------
// migrate_to, progress, empty sets and read-only connections

#[test]
fn migrate_to_stops_at_the_step() {
    let db = TempDb::new();
    let mut conn = db.open();
    assert_eq!(
        A.migrate_to(&mut conn, 2).unwrap(),
        Progress::At { step: 2, last: 5 }
    );
    assert_eq!(counter_rows(&conn), [1, 2]);
}

#[test]
fn migrate_to_never_goes_back() {
    let db = TempDb::new();
    let mut conn = db.open();
    A.migrate_to(&mut conn, 4).unwrap();
    let before = snapshot(&conn);
    assert!(matches!(
        A.migrate_to(&mut conn, 2).unwrap_err(),
        StoreError::Ahead { found: 4, known: 2 }
    ));
    assert_eq!(snapshot(&conn), before);
}

#[test]
fn migrate_to_past_the_last_step_is_refused() {
    let db = TempDb::new();
    let mut conn = db.open();
    assert!(matches!(
        A.migrate_to(&mut conn, 6).unwrap_err(),
        StoreError::InvalidSet { .. }
    ));
    assert_eq!(header(&conn), (0, 0));
}

#[test]
fn an_empty_set_marks_the_file_at_step_0() {
    let db = TempDb::new();
    let mut conn = db.open();
    assert_eq!(
        EMPTY_SET.migrate(&mut conn).unwrap(),
        Progress::At { step: 0, last: 0 }
    );
    assert_ne!(header(&conn).0, 0);
    assert_eq!(
        EMPTY_SET.progress(&conn).unwrap(),
        Progress::At { step: 0, last: 0 }
    );
    assert!(matches!(
        A.progress(&conn).unwrap_err(),
        StoreError::AnotherSet
    ));
}

#[test]
fn progress_works_on_a_read_only_connection_and_migrating_is_refused() {
    let db = TempDb::new();
    A.migrate_to(&mut db.open(), 2).unwrap();
    let mut conn = db.open_read_only();
    let before = snapshot(&conn);
    assert_eq!(
        A.progress(&conn).unwrap(),
        Progress::At { step: 2, last: 5 }
    );
    assert!(matches!(
        A.migrate(&mut conn).unwrap_err(),
        StoreError::ReadOnly
    ));
    assert_eq!(snapshot(&conn), before);
}

#[test]
fn progress_never_takes_a_write_lock() {
    let db = TempDb::new();
    A.migrate_to(&mut db.open(), 2).unwrap();
    let mut conn = db.open_read_only();
    conn.set_transaction_behavior(rusqlite::TransactionBehavior::Immediate);
    assert_eq!(
        A.progress(&conn).unwrap(),
        Progress::At { step: 2, last: 5 }
    );
    let writer = db.open();
    writer.execute_batch("BEGIN IMMEDIATE").unwrap();
    let mut conn = db.open();
    conn.set_transaction_behavior(rusqlite::TransactionBehavior::Exclusive);
    conn.busy_timeout(Duration::ZERO).unwrap();
    assert_eq!(
        A.progress(&conn).unwrap(),
        Progress::At { step: 2, last: 5 }
    );
    writer.execute_batch("ROLLBACK").unwrap();
}

#[test]
fn a_query_only_connection_is_refused() {
    let db = TempDb::new();
    let mut conn = db.open();
    conn.pragma_update(None, "query_only", true).unwrap();
    assert!(matches!(
        A.migrate(&mut conn).unwrap_err(),
        StoreError::ReadOnly
    ));
}

#[test]
fn migrating_inside_the_apps_transaction_is_refused_before_any_change() {
    let db = TempDb::new();
    let mut conn = db.open();
    conn.busy_timeout(Duration::ZERO).unwrap();
    conn.execute_batch("BEGIN").unwrap();
    assert!(matches!(
        A.migrate(&mut conn).unwrap_err(),
        StoreError::Database(_)
    ));
    conn.execute_batch("ROLLBACK").unwrap();
    assert_eq!(header(&conn), (0, 0));
    assert_eq!(busy_timeout(&conn), 0);
}

// ---------------------------------------------------------------------------------------------
// Two openers

#[test]
fn two_openers_of_one_set_apply_each_step_once() {
    for _ in 0..10 {
        let db = Arc::new(TempDb::new());
        let barrier = Arc::new(Barrier::new(2));
        let handles: Vec<_> = (0..2)
            .map(|_| {
                let (db, barrier) = (Arc::clone(&db), Arc::clone(&barrier));
                thread::spawn(move || {
                    let mut conn = db.open();
                    barrier.wait();
                    A.migrate(&mut conn)
                })
            })
            .collect();
        for handle in handles {
            assert_eq!(
                handle.join().unwrap().unwrap(),
                Progress::At { step: 5, last: 5 }
            );
        }
        assert_eq!(counter_rows(&db.open()), [1, 2, 3, 4, 5]);
    }
}

#[test]
fn two_openers_of_different_sets_on_a_new_file_cant_both_migrate_it() {
    for _ in 0..10 {
        let db = Arc::new(TempDb::new());
        let barrier = Arc::new(Barrier::new(2));
        let handles: Vec<_> = [&A, &B]
            .into_iter()
            .map(|set| {
                let (db, barrier) = (Arc::clone(&db), Arc::clone(&barrier));
                thread::spawn(move || {
                    let mut conn = db.open();
                    barrier.wait();
                    set.migrate(&mut conn)
                })
            })
            .collect();
        let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        let winners = results.iter().filter(|r| r.is_ok()).count();
        assert_eq!(winners, 1, "{results:?}");
        let loser = results.iter().find_map(|r| r.as_ref().err()).unwrap();
        assert!(matches!(loser, StoreError::AnotherSet), "{loser:?}");
        let conn = db.open();
        let (winner, other) = if results[0].is_ok() {
            (&A, &B)
        } else {
            (&B, &A)
        };
        let last = set_last(winner);
        assert_eq!(
            winner.progress(&conn).unwrap(),
            Progress::At { step: last, last }
        );
        assert!(matches!(
            other.progress(&conn).unwrap_err(),
            StoreError::AnotherSet
        ));
        let loser_table = if results[0].is_ok() {
            "table sprocket"
        } else {
            "table counter"
        };
        assert!(
            !snapshot(&conn).schema.contains(&loser_table.to_owned()),
            "the loser made nothing"
        );
    }
}

#[test]
fn an_opener_waits_for_another_openers_lock() {
    for lock in ["BEGIN IMMEDIATE", "BEGIN EXCLUSIVE"] {
        let db = TempDb::new();
        let holder = db.open();
        holder.execute_batch(lock).unwrap();
        if lock == "BEGIN EXCLUSIVE" {
            // In rollback-journal mode an exclusive lock blocks readers only once it writes.
            holder
                .execute_batch("CREATE TABLE holder (x); DROP TABLE holder;")
                .unwrap();
        }
        let path = db.path.clone();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let waiter = thread::spawn(move || {
            let mut conn = Connection::open(path).unwrap();
            unlock(&conn);
            conn.busy_timeout(Duration::ZERO).unwrap();
            ready_tx.send(()).unwrap();
            let result = A.migrate(&mut conn);
            (result, busy_timeout(&conn))
        });
        ready_rx.recv().unwrap();
        thread::sleep(Duration::from_millis(500));
        assert!(
            !waiter.is_finished(),
            "{lock}: it must wait for the lock, not fail or skip"
        );
        holder.execute_batch("COMMIT").unwrap();
        let (result, timeout_after) = waiter.join().unwrap();
        assert_eq!(result.unwrap(), Progress::At { step: 5, last: 5 }, "{lock}");
        assert_eq!(timeout_after, 0, "the app's own setting is given back");
    }
}

#[test]
fn the_apps_own_lock_wait_is_kept() {
    let db = TempDb::new();
    let mut conn = db.open();
    conn.busy_timeout(Duration::from_millis(1234)).unwrap();
    A.migrate(&mut conn).unwrap();
    assert_eq!(busy_timeout(&conn), 1234);
    let db = TempDb::new();
    let mut conn = db.open();
    conn.busy_timeout(Duration::ZERO).unwrap();
    A_FAILING.migrate(&mut conn).unwrap_err();
    assert_eq!(busy_timeout(&conn), 0, "given back after a failure too");
}

#[test]
fn a_step_cant_change_the_apps_lock_wait() {
    static CHANGES_WAIT: MigrationSet = MigrationSet::new(
        "example-h",
        &[step(
            1,
            "wait",
            "PRAGMA busy_timeout = 1; INSERT INTO missing VALUES (1);",
        )],
    );
    for initial in [0, 1234] {
        let db = TempDb::new();
        let mut conn = db.open();
        conn.busy_timeout(Duration::from_millis(initial)).unwrap();
        CHANGES_WAIT.migrate(&mut conn).unwrap_err();
        assert_eq!(busy_timeout(&conn), i64::try_from(initial).unwrap());
    }
}

// ---------------------------------------------------------------------------------------------
// check

#[test]
fn check_refuses_badly_numbered_sets_before_anything_runs() {
    static GAP: MigrationSet = MigrationSet::new(
        "example-gap",
        &[
            step(1, "a", "CREATE TABLE a (x);"),
            step(3, "c", "CREATE TABLE c (x);"),
        ],
    );
    static REPEAT: MigrationSet = MigrationSet::new(
        "example-repeat",
        &[
            step(1, "a", "CREATE TABLE a (x);"),
            step(1, "b", "CREATE TABLE b (x);"),
        ],
    );
    static STARTS_AT_2: MigrationSet =
        MigrationSet::new("example-two", &[step(2, "b", "CREATE TABLE b (x);")]);
    static STEP_0: MigrationSet =
        MigrationSet::new("example-zero", &[step(0, "z", "CREATE TABLE z (x);")]);
    static NO_NAME: MigrationSet = MigrationSet::new("", &[step(1, "a", "CREATE TABLE a (x);")]);
    static NUL: MigrationSet = MigrationSet::new(
        "example-nul",
        &[step(1, "nul", "CREATE TABLE a (x);\0CREATE TABLE b (x);")],
    );
    for set in [&GAP, &REPEAT, &STARTS_AT_2, &STEP_0, &NO_NAME, &NUL] {
        assert!(matches!(
            set.check().unwrap_err(),
            StoreError::InvalidSet { .. }
        ));
        let db = TempDb::new();
        let mut conn = db.open();
        conn.execute_batch("CREATE TABLE legacy (x);").unwrap();
        let before = snapshot(&conn);
        assert!(matches!(
            set.progress(&conn).unwrap_err(),
            StoreError::InvalidSet { .. }
        ));
        assert!(matches!(
            set.migrate(&mut conn).unwrap_err(),
            StoreError::InvalidSet { .. }
        ));
        assert!(matches!(
            set.migrate_to(&mut conn, 1).unwrap_err(),
            StoreError::InvalidSet { .. }
        ));
        assert_eq!(snapshot(&conn), before);
    }
    A.check().unwrap();
    EMPTY_SET.check().unwrap();
}

// ---------------------------------------------------------------------------------------------
// Busy (spec 011, row L31; plan Revision 2)

/// A connection at step 1 of `A`, with a 50 ms lock wait, and a second connection to the same library.
fn at_step_one(db: &TempDb) -> (Connection, Connection) {
    let mut conn = db.open();
    A.migrate_to(&mut conn, 1).unwrap();
    conn.busy_timeout(Duration::from_millis(50)).unwrap();
    (conn, db.open())
}

fn assert_busy(error: StoreError, at: Option<StepId>, what: &str) {
    match error {
        StoreError::Busy { at: found } => assert_eq!(found, at, "{what}"),
        other => panic!("{what}: expected busy, got {other:?}"),
    }
}

#[test]
fn l31_busy_taking_the_write_lock_names_no_step_and_changes_nothing() {
    let db = TempDb::new();
    let (mut conn, holder) = at_step_one(&db);
    let before = snapshot(&conn);
    holder.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert_busy(A.migrate(&mut conn).unwrap_err(), None, "migrate");
    assert_busy(A.migrate_to(&mut conn, 3).unwrap_err(), None, "migrate_to");
    holder.execute_batch("ROLLBACK").unwrap();
    assert_eq!(
        A.progress(&conn).unwrap(),
        Progress::At { step: 1, last: 5 }
    );
    assert_eq!(snapshot(&conn), before);
}

#[test]
fn l31_busy_at_a_steps_commit_names_the_step_and_keeps_the_step_before() {
    let db = TempDb::new();
    let (mut conn, holder) = at_step_one(&db);
    let before = snapshot(&conn);
    // A reader holds its lock, so the step can't commit.
    holder
        .execute_batch("BEGIN; SELECT count(*) FROM counter;")
        .unwrap();
    let widgets = Some(StepId {
        set: "example-a",
        step: 2,
        name: "widgets",
    });
    assert_busy(A.migrate(&mut conn).unwrap_err(), widgets, "migrate");
    assert_busy(
        A.migrate_to(&mut conn, 3).unwrap_err(),
        widgets,
        "migrate_to",
    );
    holder.execute_batch("COMMIT").unwrap();
    assert_eq!(
        A.progress(&conn).unwrap(),
        Progress::At { step: 1, last: 5 }
    );
    assert_eq!(snapshot(&conn), before);
}

#[test]
fn l31_progress_reports_busy_when_it_cant_read() {
    let db = TempDb::new();
    let (conn, holder) = at_step_one(&db);
    // In rollback-journal mode an exclusive lock blocks readers only once it writes.
    holder
        .execute_batch("BEGIN EXCLUSIVE; CREATE TABLE holder (x); DROP TABLE holder;")
        .unwrap();
    assert_busy(A.progress(&conn).unwrap_err(), None, "progress");
    holder.execute_batch("ROLLBACK").unwrap();
    assert_eq!(
        A.progress(&conn).unwrap(),
        Progress::At { step: 1, last: 5 }
    );
}

/// The runner's default lock wait, 5 seconds, ends in busy too. Slow, so run alone:
/// `cargo test --locked -p kafkade-store --test runner -- --ignored l31_the_default_wait`.
#[test]
#[ignore = "waits 5 seconds"]
fn l31_the_default_wait_ends_in_busy() {
    let db = TempDb::new();
    let (mut conn, holder) = at_step_one(&db);
    conn.busy_timeout(Duration::ZERO).unwrap();
    holder.execute_batch("BEGIN IMMEDIATE").unwrap();
    let started = std::time::Instant::now();
    assert_busy(A.migrate(&mut conn).unwrap_err(), None, "migrate");
    let waited = started.elapsed();
    assert!(
        waited >= Duration::from_millis(4500),
        "waited only {waited:?}"
    );
    holder.execute_batch("ROLLBACK").unwrap();
}

// ---------------------------------------------------------------------------------------------
// Categories (spec 011, FR-008)

#[test]
fn a_step_that_breaks_a_constraint_fails_with_the_category_other() {
    let db = TempDb::new();
    let mut conn = db.open();
    match A_FAILING.migrate(&mut conn).unwrap_err() {
        StoreError::StepFailed { at, cause } => {
            assert_eq!(at.step, 4);
            assert_eq!(cause.category(), ErrorCategory::Other);
            assert_eq!(cause.code() & 0xff, rusqlite::ffi::SQLITE_CONSTRAINT);
            assert_eq!(cause.reason(), None);
        }
        other => panic!("expected a failed step, got {other:?}"),
    }
}

#[test]
fn a_damaged_file_is_damaged() {
    let db = TempDb::new();
    A.migrate_to(&mut db.open(), 1).unwrap();
    // Page 1's first bytes are SQLite's header, or SQLCipher's salt: either way the file no longer reads.
    let mut bytes = std::fs::read(&db.path).unwrap();
    bytes[..16].fill(0x5a);
    std::fs::write(&db.path, bytes).unwrap();
    let mut conn = db.open();
    match A.progress(&conn).unwrap_err() {
        StoreError::Database(failure) => assert_eq!(failure.category(), ErrorCategory::Damaged),
        other => panic!("expected damage, got {other:?}"),
    }
    let migrated = A.migrate(&mut conn).unwrap_err();
    if cfg!(feature = "sqlcipher-tests") {
        // SQLCipher reports a connection it can't decrypt as read-only, and the runner checks that before any step.
        assert!(matches!(migrated, StoreError::ReadOnly), "{migrated:?}");
    } else {
        match migrated {
            StoreError::Database(failure) => {
                assert_eq!(failure.category(), ErrorCategory::Damaged)
            }
            other => panic!("expected damage, got {other:?}"),
        }
    }
}

#[cfg(unix)]
#[test]
fn a_file_without_write_permission_is_refused_as_read_only() {
    use std::os::unix::fs::PermissionsExt;
    let db = TempDb::new();
    A.migrate_to(&mut db.open(), 1).unwrap();
    std::fs::set_permissions(&db.path, std::fs::Permissions::from_mode(0o444)).unwrap();
    // SQLite opens a file it can't write read-only, and the runner checks before any step.
    let mut conn = db.open();
    let result = A.migrate(&mut conn);
    std::fs::set_permissions(&db.path, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(matches!(result.unwrap_err(), StoreError::ReadOnly));
}

#[cfg(unix)]
#[test]
fn a_library_moved_while_open_fails_its_next_step_as_read_only() {
    let db = TempDb::new();
    let mut conn = db.open();
    A.migrate_to(&mut conn, 1).unwrap();
    let mut moved = db.path.clone().into_os_string();
    moved.push(".moved");
    std::fs::rename(&db.path, &moved).unwrap();
    let result = A.migrate(&mut conn);
    let _ = std::fs::remove_file(&moved);
    let failure = match result.unwrap_err() {
        StoreError::StepFailed { cause, .. } | StoreError::Database(cause) => cause,
        other => panic!("expected a read-only failure, got {other:?}"),
    };
    assert_eq!(failure.category(), ErrorCategory::ReadOnly);
}

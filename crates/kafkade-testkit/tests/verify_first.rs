//! Verify first (spec 008, tasks T004 to T006, research R1 to R3): the child re-run, repeatable ticks, and what
//! killing a child leaves behind. Plain SQLite with made-up data; the marker is never written, so the scans pass.

use kafkade_testkit::interrupt::{self, Interruption, Stop};
use kafkade_testkit::this_test;
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};

/// Never written anywhere: these checks are about the files left, not about plaintext.
const UNUSED: &str = "KTKVERIFYUNUSED01";
/// The made-up content the fixtures do write.
const ROW: &str = "made-up row text for the fixtures";

/// A folder outside every run's folder, shared by the parent and its children through a file the setup writes.
fn outside(test: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "kafkade-testkit-verify-{}-{}",
        std::process::id(),
        test.replace("::", "-")
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

fn read_outside(dir: &Path) -> PathBuf {
    PathBuf::from(fs::read_to_string(dir.join("outside.txt")).unwrap())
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

/// T004: the child runs this very test, sends `started`, and never runs the setup, which only the parent does.
#[test]
fn the_child_runs_this_test_and_never_the_setup() {
    let test = this_test!();
    let shared = outside(&test);
    let shared_for_setup = shared.clone();
    let summary = Interruption::new()
        .setup(move |dir| {
            fs::write(dir.join("outside.txt"), shared_for_setup.to_str().unwrap()).unwrap();
            let count = shared_for_setup.join("setups");
            let n: u32 = fs::read_to_string(&count)
                .map(|t| t.trim().parse().unwrap())
                .unwrap_or(0);
            fs::write(&count, (n + 1).to_string()).unwrap();
        })
        .operation(|dir| {
            interrupt::point("first");
            fs::write(dir.join("a.txt"), ROW).unwrap();
            interrupt::point("second");
        })
        .check(|dir, _| {
            // The check runs in a child, which must see the setup's file but never run the setup itself.
            if dir.join("outside.txt").exists() {
                Ok(())
            } else {
                Err("no-setup-file")
            }
        })
        .marker(UNUSED)
        .expect_points(&["first", "second"])
        .run(&test);
    assert_eq!(summary.points, 2);
    let setups: u32 = fs::read_to_string(shared.join("setups"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    // One run to the end and one for each point: the setup ran once each, in the parent only.
    assert_eq!(setups, 3);
    let _ = fs::remove_dir_all(shared);
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// The database's bytes and every file's name and size. The journal's own header holds a random nonce, so only its
/// size is compared.
fn state(dir: &Path) -> String {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap())
        .filter(|e| e.file_type().unwrap().is_file() && e.file_name() != "outside.txt")
        .map(|e| {
            format!(
                "{}:{}",
                e.file_name().to_string_lossy(),
                e.metadata().unwrap().len()
            )
        })
        .collect();
    names.sort();
    format!(
        "{} db={:x}",
        names.join(","),
        fnv(&fs::read(dir.join("v.db")).unwrap_or_default())
    )
}

/// Writes 300 made-up rows in one transaction, ticking from SQLite's progress handler, and records the files left
/// after each stop in a file outside the run's folder.
fn recorded_writes(shared: &Path) -> Interruption {
    let shared = shared.to_path_buf();
    Interruption::new()
        .setup(move |dir| {
            fs::write(dir.join("outside.txt"), shared.to_str().unwrap()).unwrap();
            let conn = Connection::open(dir.join("v.db")).unwrap();
            conn.execute_batch("CREATE TABLE t (id INTEGER PRIMARY KEY, body TEXT NOT NULL);")
                .unwrap();
        })
        .operation(|dir| {
            let mut conn = Connection::open(dir.join("v.db")).unwrap();
            ticking(&mut conn);
            conn.execute_batch(&format!(
                "PRAGMA cache_size = 2; BEGIN;
                 WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 300)
                 INSERT INTO t (body) SELECT '{ROW} ' || i FROM n;
                 COMMIT;"
            ))
            .unwrap();
        })
        .check(|dir, stop| {
            let states = read_outside(dir).join("states");
            let mut text = fs::read_to_string(&states).unwrap_or_default();
            text.push_str(&format!("{stop:?} {}\n", state(dir)));
            fs::write(states, text).map_err(|_| "cant-record")
        })
        .marker(UNUSED)
        .expect_ticks()
}

/// T005: the progress handler's ticks are the same in every run, and a stop at one tick leaves the same files twice.
#[test]
fn a_tick_is_the_same_moment_in_every_run() {
    let test = this_test!();
    let shared = outside(&test);
    let stops = [
        Stop::Finished,
        Stop::Finished,
        Stop::Tick(7),
        Stop::Tick(7),
        Stop::Tick(400),
        Stop::Tick(400),
    ];
    for stop in &stops {
        let run = recorded_writes(&shared).try_run_stop(&test, stop);
        assert!(run.is_ok(), "{}", run.unwrap_err());
    }
    let states = fs::read_to_string(shared.join("states")).unwrap();
    let lines: Vec<&str> = states.lines().collect();
    assert_eq!(lines.len(), 6, "{states}");
    assert_eq!(lines[0], lines[1], "two runs to the end differ");
    assert_eq!(lines[2], lines[3], "two stops at tick 7 differ");
    assert_eq!(lines[4], lines[5], "two stops at tick 400 differ");
    assert_ne!(lines[2], lines[4], "different ticks left the same files");
    let _ = fs::remove_dir_all(shared);
}

/// T006: killing a child in the middle of a rollback-journal transaction leaves a hot journal holding the pages it
/// saved, and opening the database rolls it back.
#[test]
fn a_killed_transaction_leaves_a_hot_journal() {
    Interruption::new()
        .setup(|dir| {
            let conn = Connection::open(dir.join("v.db")).unwrap();
            conn.execute_batch(&format!(
                "CREATE TABLE t (id INTEGER PRIMARY KEY, body TEXT NOT NULL);
                 WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 50)
                 INSERT INTO t (body) SELECT '{ROW} ' || i FROM n;"
            ))
            .unwrap();
        })
        .operation(|dir| {
            let conn = Connection::open(dir.join("v.db")).unwrap();
            conn.execute_batch(
                "PRAGMA cache_size = 2; BEGIN;
                 UPDATE t SET body = printf('%.400c', 'x');
                 WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 500)
                 INSERT INTO t (body) SELECT printf('%.400c', 'y') FROM n;",
            )
            .unwrap();
            interrupt::point("in the transaction");
            conn.execute_batch("COMMIT;").unwrap();
        })
        .check(|dir, stop| {
            if *stop != Stop::Point("in the transaction#1".into()) {
                return Ok(());
            }
            let journal = fs::read(dir.join("v.db-journal")).map_err(|_| "no-journal")?;
            if !contains(&journal, ROW.as_bytes()) {
                return Err("journal-without-saved-pages");
            }
            let conn = Connection::open(dir.join("v.db")).map_err(|_| "cant-open")?;
            let rows: i64 = conn
                .query_row(
                    &format!("SELECT count(*) FROM t WHERE body LIKE '{ROW}%'"),
                    [],
                    |r| r.get(0),
                )
                .map_err(|_| "cant-read")?;
            if rows != 50 {
                return Err("not-rolled-back");
            }
            Ok(())
        })
        .marker(UNUSED)
        .expect_points(&["in the transaction"])
        .run(&this_test!());
}

/// T006: in WAL mode with checkpoints off, killing a child after a commit leaves the commit only in the log, which
/// opening reads.
#[test]
fn a_killed_wal_writer_leaves_its_commit_in_the_log() {
    Interruption::new()
        .setup(|dir| {
            let conn = Connection::open(dir.join("v.db")).unwrap();
            conn.execute_batch(
                "PRAGMA journal_mode = WAL;
                 CREATE TABLE t (id INTEGER PRIMARY KEY, body TEXT NOT NULL);",
            )
            .unwrap();
        })
        .operation(|dir| {
            let conn = Connection::open(dir.join("v.db")).unwrap();
            conn.execute_batch(&format!(
                "PRAGMA wal_autocheckpoint = 0; INSERT INTO t (body) VALUES ('{ROW}');"
            ))
            .unwrap();
            interrupt::point("after the commit");
        })
        .check(|dir, stop| {
            if *stop != Stop::Point("after the commit#1".into()) {
                return Ok(());
            }
            let log = fs::read(dir.join("v.db-wal")).map_err(|_| "no-log")?;
            if !contains(&log, ROW.as_bytes()) {
                return Err("commit-not-in-log");
            }
            if contains(&fs::read(dir.join("v.db")).unwrap(), ROW.as_bytes()) {
                return Err("checkpointed");
            }
            let conn = Connection::open(dir.join("v.db")).map_err(|_| "cant-open")?;
            let rows: i64 = conn
                .query_row("SELECT count(*) FROM t", [], |r| r.get(0))
                .map_err(|_| "cant-read")?;
            if rows == 1 {
                Ok(())
            } else {
                Err("commit-lost")
            }
        })
        .marker(UNUSED)
        .expect_points(&["after the commit"])
        .run(&this_test!());
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

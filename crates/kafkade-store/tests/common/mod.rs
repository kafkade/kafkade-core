//! Helpers shared by this crate's tests. Every library here is made up, in a temporary folder that removes itself.
//!
//! The builders make libraries with `rusqlite` directly, not with this crate, so opening can be tested on its own.
//! They give SQLCipher the key as SQL text, which only test code may do.

#![allow(dead_code)]

use kafkade_crypt::{AppId, DatabaseKey};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// A folder under the system's temporary folder, removed with everything in it when dropped.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> TempDir {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        let name = format!(
            "kafkade-store-test-{}-{}-{nanos}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        fs::create_dir(&path).expect("make a temporary folder");
        TempDir(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// The path of a database called `library.db` in this folder.
    pub fn db(&self) -> PathBuf {
        self.0.join("library.db")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn app() -> AppId {
    AppId::new("test-app").expect("a valid app id")
}

pub fn other_app() -> AppId {
    AppId::new("other-app").expect("a valid app id")
}

/// A made-up key: 32 copies of `n`.
pub fn key(n: u8) -> DatabaseKey {
    DatabaseKey::from_bytes(&[n; 32])
}

/// The path of a file beside the database: `suffix` added to its name, such as `-wal` or `.kchk`.
pub fn beside(db: &Path, suffix: &str) -> PathBuf {
    let mut name = db.file_name().expect("a file name").to_os_string();
    name.push(suffix);
    db.with_file_name(name)
}

/// What one folder entry is, as `symlink_metadata` sees it: never following a link.
#[derive(Debug, PartialEq, Eq)]
pub enum Entry {
    /// A regular file, with its size and SHA-256.
    File(u64, [u8; 32]),
    /// A folder; its contents aren't recorded.
    Folder,
    /// A link, with where it points.
    Link(PathBuf),
    /// Anything else.
    Other,
}

/// Every entry in a folder, by name: regular files with their size and SHA-256, and folders and links by kind.
#[derive(Debug, PartialEq, Eq)]
pub struct Snapshot(BTreeMap<String, Entry>);

pub fn snapshot(dir: &Path) -> Snapshot {
    let mut entries = BTreeMap::new();
    for entry in fs::read_dir(dir).expect("read the folder") {
        let entry = entry.expect("a folder entry");
        let path = entry.path();
        let kind = fs::symlink_metadata(&path)
            .expect("read an entry's metadata")
            .file_type();
        let recorded = if kind.is_symlink() {
            Entry::Link(fs::read_link(&path).expect("read a link"))
        } else if kind.is_dir() {
            Entry::Folder
        } else if kind.is_file() {
            // An empty file's content is known without reading it. On Windows a held lease locks its empty file
            // against reads (file locks are mandatory there), so reading it would fail.
            let bytes = if fs::metadata(&path).expect("read a file's size").len() == 0 {
                Vec::new()
            } else {
                fs::read(&path).expect("read a file")
            };
            Entry::File(bytes.len() as u64, Sha256::digest(&bytes).into())
        } else {
            Entry::Other
        };
        entries.insert(entry.file_name().to_string_lossy().into_owned(), recorded);
    }
    Snapshot(entries)
}

impl Snapshot {
    pub fn names(&self) -> Vec<&str> {
        self.0.keys().map(String::as_str).collect()
    }

    /// The entry called `name`, if there is one.
    pub fn entry(&self, name: &str) -> Option<&Entry> {
        self.0.get(name)
    }
}

/// Writes a key check for `key` beside the database.
pub fn write_key_check(db: &Path, key: &DatabaseKey, app: &AppId) {
    let check = kafkade_crypt::KeyCheck::make(key, app).expect("make a key check");
    fs::write(beside(db, ".kchk"), check.to_bytes()).expect("write the key check");
}

/// Changes one bit of the file at `offset`.
pub fn flip_bit(path: &Path, offset: usize) {
    let mut bytes = fs::read(path).expect("read the file");
    bytes[offset] ^= 0x01;
    fs::write(path, bytes).expect("write the file");
}

/// Writes an unencrypted SQLite database with one table.
pub fn plain_database(db: &Path) {
    let conn = rusqlite::Connection::open(db).expect("open");
    conn.execute_batch("CREATE TABLE note (id INTEGER PRIMARY KEY, body TEXT NOT NULL);")
        .expect("make a table");
}

// Not every test file uses the builders.
#[cfg(feature = "sqlcipher-tests")]
#[allow(unused_imports)]
pub use sqlcipher::*;

#[cfg(feature = "sqlcipher-tests")]
mod sqlcipher {
    use super::*;
    use rusqlite::Connection;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Journal {
        Rollback,
        WriteAhead,
    }

    /// Opens (or creates) an encrypted database, giving the key as SQL text. Test code only.
    pub fn keyed(db: &Path, key: &DatabaseKey) -> Connection {
        let conn = Connection::open(db).expect("open");
        let hex: String = key.expose().iter().map(|b| format!("{b:02x}")).collect();
        conn.execute_batch(&format!("PRAGMA key = \"x'{hex}'\";"))
            .expect("apply the key");
        conn
    }

    /// Makes an encrypted library with a table of ten notes, in the given journal mode, and closes it cleanly.
    pub fn library(db: &Path, key: &DatabaseKey, journal: Journal) {
        let conn = keyed(db, key);
        let mode = match journal {
            Journal::Rollback => "DELETE",
            Journal::WriteAhead => "WAL",
        };
        let set: String = conn
            .query_row(&format!("PRAGMA journal_mode = {mode}"), [], |row| {
                row.get(0)
            })
            .expect("set the journal mode");
        assert_eq!(set.to_ascii_uppercase(), mode);
        conn.execute_batch(
            "CREATE TABLE note (id INTEGER PRIMARY KEY, body TEXT NOT NULL);
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 10)
             INSERT INTO note (body) SELECT 'made-up note ' || i FROM n;",
        )
        .expect("fill the library");
        conn.close().expect("close");
    }

    /// A library and its key check.
    pub fn library_with_check(db: &Path, key: &DatabaseKey, app: &AppId, journal: Journal) {
        library(db, key, journal);
        write_key_check(db, key, app);
    }

    /// The number of notes, read with the key given as SQL text.
    pub fn notes(db: &Path, key: &DatabaseKey) -> i64 {
        keyed(db, key)
            .query_row("SELECT count(*) FROM note", [], |row| row.get(0))
            .expect("count the notes")
    }

    /// Makes a rollback-journal library at `db` whose journal is hot, as if the app stopped in the middle of a
    /// write: the copy is taken while the change is half written to the database file.
    pub fn library_with_hot_journal(db: &Path, key: &DatabaseKey) {
        let work = TempDir::new();
        let source = work.db();
        library(&source, key, Journal::Rollback);
        let conn = keyed(&source, key);
        // A tiny cache makes SQLite write changed pages to the file before the transaction ends.
        conn.execute_batch("PRAGMA cache_size = 2; BEGIN;")
            .expect("begin");
        conn.execute_batch(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000)
             INSERT INTO note (body) SELECT printf('%.500c', 'x') FROM n;",
        )
        .expect("write in the middle of a transaction");
        let journal = beside(&source, "-journal");
        assert!(
            fs::metadata(&journal).map(|m| m.len() > 0).unwrap_or(false),
            "the transaction should have a journal"
        );
        fs::copy(&source, db).expect("copy the database");
        fs::copy(&journal, beside(db, "-journal")).expect("copy the journal");
        conn.execute_batch("ROLLBACK;").expect("roll back");
    }

    /// What a library holds at its last commit, read through SQLite with the key given as SQL text.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Committed {
        pub application_id: u32,
        pub user_version: u32,
        pub schema: Vec<String>,
        pub notes: i64,
    }

    /// Reads a library's header values, schema and note count.
    pub fn committed(db: &Path, key: &DatabaseKey) -> Committed {
        let conn = keyed(db, key);
        let id: i32 = conn
            .query_row("PRAGMA application_id", [], |r| r.get(0))
            .expect("read application_id");
        let version: i32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .expect("read user_version");
        let mut statement = conn
            .prepare("SELECT type || ':' || name FROM sqlite_schema ORDER BY name")
            .expect("read the schema");
        let schema = statement
            .query_map([], |r| r.get(0))
            .expect("read the schema")
            .collect::<Result<Vec<String>, _>>()
            .expect("read the schema");
        drop(statement);
        let notes = conn
            .query_row("SELECT count(*) FROM note", [], |r| r.get(0))
            .expect("count the notes");
        Committed {
            application_id: id.cast_unsigned(),
            user_version: version.cast_unsigned(),
            schema,
            notes,
        }
    }

    /// Makes a rollback-journal library at `db` whose journal is hot, like [`library_with_hot_journal`], after
    /// `prepare` has committed its header values and schema on a new, empty database. The interrupted transaction
    /// also changes `user_version`, so a rollback that happened shows in the header. Returns the committed state.
    pub fn library_with_hot_journal_from(
        db: &Path,
        key: &DatabaseKey,
        prepare: fn(&mut Connection),
    ) -> Committed {
        let work = TempDir::new();
        let source = work.db();
        let mut conn = keyed(&source, key);
        let mode: String = conn
            .query_row("PRAGMA journal_mode = DELETE", [], |r| r.get(0))
            .expect("set the journal mode");
        assert_eq!(mode.to_ascii_uppercase(), "DELETE");
        prepare(&mut conn);
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS note (id INTEGER PRIMARY KEY, body TEXT NOT NULL);
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 10)
             INSERT INTO note (body) SELECT 'made-up note ' || i FROM n;",
        )
        .expect("fill the library");
        let before = committed(&source, key);
        // A tiny cache makes SQLite write changed pages to the file before the transaction ends.
        conn.execute_batch("PRAGMA cache_size = 2; BEGIN; PRAGMA user_version = 4242;")
            .expect("begin");
        conn.execute_batch(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000)
             INSERT INTO note (body) SELECT printf('%.500c', 'x') FROM n;",
        )
        .expect("write in the middle of a transaction");
        let journal = beside(&source, "-journal");
        assert!(
            fs::metadata(&journal).map(|m| m.len() > 0).unwrap_or(false),
            "the transaction should have a journal"
        );
        fs::copy(&source, db).expect("copy the database");
        fs::copy(&journal, beside(db, "-journal")).expect("copy the journal");
        conn.execute_batch("ROLLBACK;").expect("roll back");
        before
    }

    /// Makes a write-ahead-log library at `db` whose last note is only in the log, without the log's index, as if
    /// the app stopped before closing.
    pub fn library_with_log_to_recover(db: &Path, key: &DatabaseKey) {
        let work = TempDir::new();
        library(&work.db(), key, Journal::WriteAhead);
        let writer = keyed(&work.db(), key);
        writer
            .execute_batch("PRAGMA wal_autocheckpoint = 0; INSERT INTO note (body) VALUES ('only in the log');")
            .expect("write to the log");
        fs::copy(work.db(), db).expect("copy the database");
        fs::copy(beside(&work.db(), "-wal"), beside(db, "-wal")).expect("copy the log");
    }

    /// Holds the library with an exclusive lock until dropped.
    pub fn hold(db: &Path, key: &DatabaseKey) -> Connection {
        let conn = keyed(db, key);
        conn.execute_batch("PRAGMA locking_mode = EXCLUSIVE; BEGIN EXCLUSIVE;")
            .expect("hold the library");
        conn
    }

    /// What the child process of `hold_in_another_process` does, and where.
    const CHILD: &str = "KAFKADE_STORE_TEST_CHILD";
    const CHILD_LIBRARY: &str = "KAFKADE_STORE_TEST_CHILD_LIBRARY";
    const CHILD_SIGNALS: &str = "KAFKADE_STORE_TEST_CHILD_SIGNALS";

    /// What a child process holds open on a library made with `key(1)`.
    #[derive(Clone, Copy, Debug)]
    pub enum Held {
        /// A rollback write part way through, with changed pages already in the database file.
        RollbackWrite,
        /// A committed write that is only in the log.
        LogWrite,
        /// An exclusive lock, as `hold` takes.
        Exclusive,
    }

    impl Held {
        fn name(self) -> &'static str {
            match self {
                Held::RollbackWrite => "rollback-write",
                Held::LogWrite => "log-write",
                Held::Exclusive => "exclusive",
            }
        }
    }

    /// Runs only as the child of `hold_in_another_process`, in every test binary that uses `common`: holds what it is
    /// asked to until the parent says it is done.
    #[test]
    fn child_holding_a_library() {
        let (Ok(what), Ok(db), Ok(signals)) = (
            std::env::var(CHILD),
            std::env::var(CHILD_LIBRARY),
            std::env::var(CHILD_SIGNALS),
        ) else {
            return;
        };
        let signals = Path::new(&signals);
        if what == "read" {
            // One read with a zero busy timeout, its result left for the parent: "ok" or SQLite's extended code.
            let reader = keyed(Path::new(&db), &key(1));
            reader
                .busy_timeout(std::time::Duration::ZERO)
                .expect("no busy timeout");
            let result =
                match reader.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(())) {
                    Ok(()) => "ok".to_owned(),
                    Err(rusqlite::Error::SqliteFailure(f, _)) => f.extended_code.to_string(),
                    Err(other) => panic!("unexpected error: {other}"),
                };
            fs::write(signals.join("result"), result).expect("leave the result");
            return;
        }
        let holder = keyed(Path::new(&db), &key(1));
        let sql = match what.as_str() {
            "rollback-write" => {
                "PRAGMA cache_size = 2; BEGIN;
                 WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000)
                 INSERT INTO note (body) SELECT printf('%.500c', 'x') FROM n;"
            }
            "log-write" => {
                "PRAGMA wal_autocheckpoint = 0; INSERT INTO note (body) VALUES ('only in the log');"
            }
            "exclusive" => "PRAGMA locking_mode = EXCLUSIVE; BEGIN EXCLUSIVE;",
            other => panic!("unknown child: {other}"),
        };
        holder.execute_batch(sql).expect("hold the library");
        fs::write(signals.join("ready"), b"").expect("say ready");
        let started = std::time::Instant::now();
        while !signals.join("done").exists() {
            assert!(
                started.elapsed().as_secs() < 60,
                "the parent never finished"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        if what != "log-write" {
            holder.execute_batch("ROLLBACK;").expect("let go");
        }
    }

    /// Runs `while_held` while another process holds `held` on the library at `db`, made with `key(1)`. The signals
    /// between the two processes live in a folder of their own, so the library's folder holds only the library.
    pub fn hold_in_another_process(db: &Path, held: Held, while_held: impl FnOnce()) {
        let signals = TempDir::new();
        let mut child =
            std::process::Command::new(std::env::current_exe().expect("this test binary"))
                .args([
                    "--exact",
                    "common::sqlcipher::child_holding_a_library",
                    "--nocapture",
                ])
                .env(CHILD, held.name())
                .env(CHILD_LIBRARY, db)
                .env(CHILD_SIGNALS, signals.path())
                .spawn()
                .expect("start the child");
        let started = std::time::Instant::now();
        while !signals.path().join("ready").exists() {
            assert!(
                started.elapsed().as_secs() < 60,
                "the child never got ready"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        // Tells the child it is done even if `while_held` panics, so it never waits out its time limit.
        struct Done(PathBuf);
        impl Drop for Done {
            fn drop(&mut self) {
                let _ = fs::write(&self.0, b"");
            }
        }
        {
            let _done = Done(signals.path().join("done"));
            while_held();
        }
        assert!(child.wait().expect("wait for the child").success());
    }

    /// Reads the library at `db`, made with `key(1)`, once from another process with a zero busy timeout: `Ok` if it
    /// read, or SQLite's extended code.
    pub fn read_from_another_process(db: &Path) -> Result<(), i32> {
        let signals = TempDir::new();
        let status = std::process::Command::new(std::env::current_exe().expect("this test binary"))
            .args([
                "--exact",
                "common::sqlcipher::child_holding_a_library",
                "--nocapture",
            ])
            .env(CHILD, "read")
            .env(CHILD_LIBRARY, db)
            .env(CHILD_SIGNALS, signals.path())
            .status()
            .expect("run the child");
        assert!(status.success());
        let result = fs::read_to_string(signals.path().join("result")).expect("the child's result");
        match result.as_str() {
            "ok" => Ok(()),
            code => Err(code.parse().expect("an extended code")),
        }
    }
}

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

/// Every file in a folder, by name, with its size and SHA-256.
#[derive(Debug, PartialEq, Eq)]
pub struct Snapshot(BTreeMap<String, (u64, [u8; 32])>);

pub fn snapshot(dir: &Path) -> Snapshot {
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(dir).expect("read the folder") {
        let entry = entry.expect("a folder entry");
        let bytes = fs::read(entry.path()).expect("read a file");
        let hash: [u8; 32] = Sha256::digest(&bytes).into();
        files.insert(
            entry.file_name().to_string_lossy().into_owned(),
            (bytes.len() as u64, hash),
        );
    }
    Snapshot(files)
}

impl Snapshot {
    pub fn names(&self) -> Vec<&str> {
        self.0.keys().map(String::as_str).collect()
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
}

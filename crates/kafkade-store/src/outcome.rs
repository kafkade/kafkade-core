//! What creating and opening return.

use rusqlite::Connection;
use std::fmt;
use std::ops::{Deref, DerefMut};
use std::path::PathBuf;

/// The crypto provider the app built SQLCipher with. The app names it; anything else is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Provider {
    /// Apple's CommonCrypto.
    CommonCrypto,
    /// OpenSSL.
    OpenSsl,
    /// LibTomCrypt.
    LibTomCrypt,
}

impl Provider {
    /// The name SQLCipher reports for this provider in `PRAGMA cipher_provider`.
    pub(crate) fn sqlcipher_name(self) -> &'static str {
        match self {
            Provider::CommonCrypto => "commoncrypto",
            Provider::OpenSsl => "openssl",
            Provider::LibTomCrypt => "libtomcrypt",
        }
    }
}

/// Whether `open` may repair a journal. A repair happens only if the key check also matches the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Repair {
    /// Report a journal that must be repaired, and change nothing.
    Refuse,
    /// Repair it, if the key check matches the key.
    AllowIfKeyCheckMatches,
}

/// The journal format a library's file records: the one journal fact SQLite keeps in the database itself. Rollback
/// variants such as `persist` or `truncate` are a connection's setting, not the file's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum JournalFormat {
    /// A rollback journal, `-journal` beside the database.
    Rollback,
    /// A write-ahead log, `-wal` beside the database, with its index, `-shm`.
    WriteAhead,
}

/// Why a library can't be read until it is repaired.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RepairReason {
    /// A rollback journal must be rolled back.
    RollbackJournal,
    /// A write-ahead log has no index beside it, or one SQLite can't use without writing. An index of zeros is read,
    /// not reported.
    LogIndex,
}

/// The state of the key check beside an open library.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyCheckState {
    /// Made from this key.
    Matches,
    /// Missing, unreadable, or made from another key. [`Library::repair_key_check`] may write a new one.
    NeedsRepair,
    /// A newer version than this build knows. Kept and left alone; it can't be repaired.
    Unsupported,
}

/// An open, writable library. It derefs to its [`rusqlite::Connection`], ready for the migration runner.
///
/// Its connection keeps SQLite's temporary storage, which SQLCipher doesn't encrypt, in memory: `PRAGMA temp_store` is
/// 2, and the database code lets that hold. The app must not change `temp_store`; nothing stops it or notices.
pub struct Library {
    pub(crate) conn: Connection,
    pub(crate) db: PathBuf,
    pub(crate) provider: Provider,
}

impl Library {
    /// The connection, for an app that keeps it on its own. It still keeps temporary storage in memory, and the app
    /// must not change that.
    pub fn into_connection(self) -> Connection {
        self.conn
    }
}

impl Deref for Library {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        &self.conn
    }
}

impl DerefMut for Library {
    fn deref_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }
}

impl fmt::Debug for Library {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Library(..)")
    }
}

/// A library that opened.
#[derive(Debug)]
#[non_exhaustive]
pub struct Opened {
    /// The open, writable library.
    pub library: Library,
    /// The state of its key check.
    pub key_check: KeyCheckState,
    /// A journal was repaired during this open.
    pub repaired: bool,
    /// The database's header, read in the same read transaction as the key's proof, after any repair: the header a
    /// rollback restored, with no other connection writing in between. Classify it with
    /// [`Header::standing`](crate::Header::standing) (spec 011, row L30).
    pub header: crate::Header,
}

/// Why the database code isn't safe to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum UnsafeEngine {
    /// The linked SQLite isn't SQLCipher.
    NotSqlcipher,
    /// SQLCipher is older than the minimum this package accepts.
    TooOld,
    /// SQLCipher uses another crypto provider than the app named.
    WrongProvider,
    /// This package was built without its `sqlcipher` feature, so it can't give SQLCipher a key.
    KeySupportNotBuilt,
    /// The database code could keep temporary storage, which SQLCipher doesn't encrypt, in files.
    TemporaryFiles,
}

/// Why creating, opening or repairing a key check didn't happen. None of these means "make a new library".
///
/// Messages name the result only: never the path, the key, the key check's bytes or the library's content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum OpenError {
    /// The database code isn't safe to use. No file was touched.
    UnsafeEngine(UnsafeEngine),
    /// There is no database at the path. Nothing was created.
    NotFound,
    /// The file is empty, or an unencrypted SQLite database. It is unchanged.
    NotEncrypted,
    /// The database doesn't open, and the key check doesn't match the key.
    ProbablyWrongKey,
    /// The database doesn't open, though the key check matches. Keep the library.
    ProbablyDamaged,
    /// The database doesn't open, and the key check is missing, unreadable or newer.
    WrongKeyOrDamaged,
    /// A journal must be repaired before the database can be read. Nothing was changed.
    NeedsRepair,
    /// Another connection holds the library.
    Busy,
    /// Creating found the database, a journal file or a key check already there. Nothing was changed.
    AlreadyExists,
    /// The key check is a newer version than this build knows, so it is left alone.
    KeyCheckNewer,
    /// The key check already matches the key, so there is nothing to repair.
    KeyCheckFine,
    /// The library passed the read-only check, but can't be opened for writing.
    CantWrite,
    /// A file operation failed.
    File(std::io::ErrorKind),
    /// SQLite reported another result.
    Database(SqliteFailure),
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpenError::UnsafeEngine(UnsafeEngine::NotSqlcipher) => {
                f.write_str("the database code isn't SQLCipher")
            }
            OpenError::UnsafeEngine(UnsafeEngine::TooOld) => {
                f.write_str("SQLCipher is older than the minimum")
            }
            OpenError::UnsafeEngine(UnsafeEngine::WrongProvider) => {
                f.write_str("SQLCipher uses another crypto provider than expected")
            }
            OpenError::UnsafeEngine(UnsafeEngine::KeySupportNotBuilt) => {
                f.write_str("kafkade-store was built without its sqlcipher feature")
            }
            OpenError::UnsafeEngine(UnsafeEngine::TemporaryFiles) => {
                f.write_str("the database code could keep temporary storage in unencrypted files")
            }
            OpenError::NotFound => f.write_str("there is no library here"),
            OpenError::NotEncrypted => f.write_str("the file isn't an encrypted library"),
            OpenError::ProbablyWrongKey => {
                f.write_str("the library doesn't open: probably the wrong key")
            }
            OpenError::ProbablyDamaged => f.write_str("the library doesn't open: probably damaged"),
            OpenError::WrongKeyOrDamaged => {
                f.write_str("the library doesn't open: the wrong key or damage, unknown which")
            }
            OpenError::NeedsRepair => {
                f.write_str("a journal must be repaired before the library can be read")
            }
            OpenError::Busy => f.write_str("another connection holds the library"),
            OpenError::AlreadyExists => f.write_str("a library is already here"),
            OpenError::KeyCheckNewer => {
                f.write_str("the key check is a newer version, so it is left alone")
            }
            OpenError::KeyCheckFine => f.write_str("the key check already matches"),
            OpenError::CantWrite => f.write_str("the library can't be opened for writing"),
            OpenError::File(kind) => write!(f, "file error: {kind}"),
            OpenError::Database(failure) => write!(f, "database error: {failure}"),
        }
    }
}

impl std::error::Error for OpenError {}

/// Why [`create`](crate::create) didn't return a library, and what this call left at the path (spec 010, research R6).
///
/// The stages are about what this call did, never about what else may be at the path: `published() == false` doesn't
/// mean the path is empty. Before creating again or reusing a saved key, inspect it. Messages name the stage only;
/// [`source`](std::error::Error::source) gives the cause.
#[derive(Debug)]
#[non_exhaustive]
pub enum CreateError {
    /// This call put none of the library's files at the path; it may have left leftovers, which the next creation
    /// removes. With [`OpenError::AlreadyExists`], a library file was already there, and nothing was changed.
    NotCreated(OpenError),
    /// The migration set or the step is invalid, and no file was touched; or a step failed on the temporary database,
    /// which was removed. Either way this call put nothing at the path. A failed step carries its
    /// [`SqliteFailure`].
    Migration(crate::StoreError),
    /// This call put the library at the path, at the creation step, but not its key check. Open it: opening says the
    /// key check needs repair, and [`Library::repair_key_check`] writes it.
    PublishedWithoutKeyCheck(OpenError),
    /// This call put the library and its key check at the path, but syncing the folder or opening the library failed.
    /// Open it.
    Published(OpenError),
    /// The app's first-rows step changed something the store protects, so nothing was put at the path, and the
    /// temporary database was removed (spec 014).
    FirstRowsRefused(FirstRowsChange),
}

/// What an app's first-rows step changed, so creating refused it (spec 014, rows L48 and L49).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FirstRowsChange {
    /// The step ended the store's transaction itself.
    Transaction,
    /// The library's `application_id` or `user_version`.
    Marks,
    /// Its temporary storage, no longer in memory.
    TemporaryStorage,
    /// The library no longer opens with the key, or reads another header.
    Key,
}

impl fmt::Display for FirstRowsChange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            FirstRowsChange::Transaction => "the first rows ended the store's transaction",
            FirstRowsChange::Marks => "the first rows changed the library's migration marks",
            FirstRowsChange::TemporaryStorage => {
                "the first rows moved temporary storage out of memory"
            }
            FirstRowsChange::Key => "the first rows changed the library's key",
        })
    }
}

/// Why [`create_with`](crate::create_with) returned no library: the store's own failure, or the app's first-rows step's.
#[derive(Debug)]
pub enum CreateWithError<E> {
    /// Creating itself refused or failed, as [`CreateError`] says.
    Store(CreateError),
    /// The app's first-rows step returned this failure, unchanged. Nothing was put at the path.
    FirstRows(E),
}

impl<E> CreateWithError<E> {
    /// This call put a library at the path. `false` doesn't mean the path is empty.
    pub fn published(&self) -> bool {
        matches!(self, CreateWithError::Store(e) if e.published())
    }
}

impl<E: fmt::Display> fmt::Display for CreateWithError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CreateWithError::Store(e) => e.fmt(f),
            CreateWithError::FirstRows(e) => {
                write!(f, "no library was created: the first rows failed: {e}")
            }
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for CreateWithError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CreateWithError::Store(e) => Some(e),
            CreateWithError::FirstRows(e) => Some(e),
        }
    }
}

impl<E> From<CreateError> for CreateWithError<E> {
    fn from(e: CreateError) -> CreateWithError<E> {
        CreateWithError::Store(e)
    }
}

impl CreateError {
    /// This call put a library at the path. `false` doesn't mean the path is empty.
    pub fn published(&self) -> bool {
        matches!(
            self,
            CreateError::PublishedWithoutKeyCheck(_) | CreateError::Published(_)
        )
    }
}

impl fmt::Display for CreateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            CreateError::NotCreated(_) => "no library was created",
            CreateError::Migration(_) => {
                "no library was created: the migration set or a step failed"
            }
            CreateError::PublishedWithoutKeyCheck(_) => {
                "the library was created without its key check"
            }
            CreateError::Published(_) => {
                "the library and its key check were created, but it didn't open"
            }
            CreateError::FirstRowsRefused(_) => {
                "no library was created: the first rows changed what the store protects"
            }
        })
    }
}

impl std::error::Error for CreateError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CreateError::NotCreated(e)
            | CreateError::PublishedWithoutKeyCheck(e)
            | CreateError::Published(e) => Some(e),
            CreateError::Migration(e) => Some(e),
            CreateError::FirstRowsRefused(_) => None,
        }
    }
}

impl From<std::io::Error> for OpenError {
    fn from(e: std::io::Error) -> OpenError {
        OpenError::File(e.kind())
    }
}

/// A failure SQLite reported, as its extended result code and a category (spec 011, D3). It never holds SQL text,
/// paths or anything read from a library.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct SqliteFailure {
    code: i32,
    reason: Option<&'static str>,
}

impl SqliteFailure {
    /// The failure behind `e`. A failure that didn't come from SQLite is `SQLITE_ERROR`.
    pub(crate) fn of(e: &rusqlite::Error) -> SqliteFailure {
        SqliteFailure::from_code(match e {
            rusqlite::Error::SqliteFailure(f, _) => f.extended_code.get(),
            rusqlite::Error::SqlInputError { error, .. } => error.extended_code.get(),
            _ => rusqlite::ffi::SQLITE_ERROR,
        })
    }

    /// The failure with SQLite's extended result code `code`, for an app's own tests.
    pub fn from_code(code: i32) -> SqliteFailure {
        SqliteFailure { code, reason: None }
    }

    /// The runner's own refusal of a step, with its fixed reason (spec 011, plan Revision 1).
    pub(crate) fn refused(reason: &'static str) -> SqliteFailure {
        SqliteFailure {
            code: rusqlite::ffi::SQLITE_MISUSE,
            reason: Some(reason),
        }
    }

    /// The runner's own fixed reason, when it refused a step itself. Never SQL or anything read from a library.
    pub fn reason(&self) -> Option<&'static str> {
        self.reason
    }

    /// SQLite's extended result code. A failure that didn't come from SQLite is `SQLITE_ERROR` (1).
    pub fn code(&self) -> i32 {
        self.code
    }

    /// What kind of failure it is, from SQLite's primary result code.
    pub fn category(&self) -> ErrorCategory {
        use rusqlite::ffi;
        match self.code & 0xff {
            ffi::SQLITE_READONLY | ffi::SQLITE_PERM => ErrorCategory::ReadOnly,
            ffi::SQLITE_FULL => ErrorCategory::OutOfSpace,
            ffi::SQLITE_CORRUPT | ffi::SQLITE_NOTADB => ErrorCategory::Damaged,
            ffi::SQLITE_IOERR | ffi::SQLITE_CANTOPEN => ErrorCategory::Io,
            _ => ErrorCategory::Other,
        }
    }
}

impl fmt::Display for SqliteFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.category(), self.code)?;
        match self.reason {
            Some(reason) => write!(f, ": {reason}"),
            None => Ok(()),
        }
    }
}

impl fmt::Debug for SqliteFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = f.debug_struct("SqliteFailure");
        debug
            .field("code", &self.code)
            .field("category", &self.category());
        if let Some(reason) = self.reason {
            debug.field("reason", &reason);
        }
        debug.finish()
    }
}

/// What kind of failure SQLite reported. Busy is never a category: it has its own result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorCategory {
    /// The database or its folder can't be written.
    ReadOnly,
    /// The disk is full.
    OutOfSpace,
    /// The file is damaged or isn't a database.
    Damaged,
    /// Reading or writing the file failed.
    Io,
    /// Anything else.
    Other,
}

impl fmt::Display for ErrorCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ErrorCategory::ReadOnly => "read-only",
            ErrorCategory::OutOfSpace => "out of space",
            ErrorCategory::Damaged => "damaged",
            ErrorCategory::Io => "I/O",
            ErrorCategory::Other => "other",
        })
    }
}

/// The extended result code of a SQLite error, or `SQLITE_ERROR` when there is none.
pub(crate) fn code(e: &rusqlite::Error) -> i32 {
    SqliteFailure::of(e).code()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::ffi;

    /// Spec 011, research R4: each primary code's category, with extended codes.
    #[test]
    fn each_code_has_the_category_research_r4_gives() {
        let cases = [
            (ffi::SQLITE_READONLY, ErrorCategory::ReadOnly),
            (ffi::SQLITE_READONLY_DBMOVED, ErrorCategory::ReadOnly),
            (ffi::SQLITE_PERM, ErrorCategory::ReadOnly),
            (ffi::SQLITE_FULL, ErrorCategory::OutOfSpace),
            (ffi::SQLITE_CORRUPT, ErrorCategory::Damaged),
            (ffi::SQLITE_CORRUPT_INDEX, ErrorCategory::Damaged),
            (ffi::SQLITE_NOTADB, ErrorCategory::Damaged),
            (ffi::SQLITE_IOERR, ErrorCategory::Io),
            (ffi::SQLITE_IOERR_WRITE, ErrorCategory::Io),
            (ffi::SQLITE_CANTOPEN, ErrorCategory::Io),
            (ffi::SQLITE_ERROR, ErrorCategory::Other),
            (ffi::SQLITE_CONSTRAINT_UNIQUE, ErrorCategory::Other),
            (ffi::SQLITE_MISUSE, ErrorCategory::Other),
        ];
        for (code, category) in cases {
            let failure = SqliteFailure::from_code(code);
            assert_eq!(failure.category(), category, "code {code}");
            assert_eq!(failure.code(), code);
        }
    }

    #[test]
    fn a_failure_that_didnt_come_from_sqlite_is_sqlite_error() {
        let failure = SqliteFailure::of(&rusqlite::Error::InvalidQuery);
        assert_eq!(failure.code(), ffi::SQLITE_ERROR);
        assert_eq!(failure.category(), ErrorCategory::Other);
    }

    /// FR-009: the text shows the category and the code number, and nothing else.
    #[test]
    fn the_text_is_the_category_and_the_code_only() {
        let failure = SqliteFailure::of(&rusqlite::Error::SqlInputError {
            error: ffi::Error::new(ffi::SQLITE_FULL),
            msg: "made-up message with secret-marker".to_owned(),
            sql: "INSERT INTO secret_table VALUES ('secret-marker')".to_owned(),
            offset: 0,
        });
        assert_eq!(failure.to_string(), "out of space (13)");
        assert_eq!(
            format!("{failure:?}"),
            "SqliteFailure { code: 13, category: OutOfSpace }"
        );
    }

    /// Plan Revision 1: the runner's own fixed reason follows the category, in both forms.
    #[test]
    fn a_refusal_shows_its_fixed_reason_after_the_category() {
        let failure = SqliteFailure::refused("a step ended its own transaction");
        assert_eq!(failure.category(), ErrorCategory::Other);
        assert_eq!(failure.reason(), Some("a step ended its own transaction"));
        assert_eq!(
            failure.to_string(),
            "other (21): a step ended its own transaction"
        );
        assert_eq!(
            format!("{failure:?}"),
            "SqliteFailure { code: 21, category: Other, reason: \"a step ended its own transaction\" }"
        );
    }
}

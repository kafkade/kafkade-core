//! The library's files: their names and leftovers, how the read-only check must read them, and writes that happen in
//! one step (spec 005, data model "The library's files", research R6 and R7; spec 010, research R11 and R12).

use crate::outcome::OpenError;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// The prefix, after the database's file name, of a database being created: `library.db.creating-` and 16 lowercase
/// hexadecimal digits, with its own `-journal` while a migration step runs.
pub const CREATING: &str = ".creating-";

/// The prefix, after the database's file name, of a key check being written: `library.db.kchk.tmp-` and 16 lowercase
/// hexadecimal digits.
pub const WRITING_KEY_CHECK: &str = ".kchk.tmp-";

/// How many hexadecimal digits follow a leftover's prefix.
const SUFFIX_DIGITS: usize = 16;

/// The paths of one library's files, from its database's path
/// ([vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#local-library)).
///
/// The database, its journal, its log, the log's index and its key check are the library's files: if any of them is
/// there, a library is there. The store's temporary names beside them are leftovers, never a library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryPaths {
    pub(crate) db: PathBuf,
    pub(crate) journal: PathBuf,
    pub(crate) wal: PathBuf,
    pub(crate) shm: PathBuf,
    pub(crate) key_check: PathBuf,
    pub(crate) lease: PathBuf,
}

/// A temporary name of this package's, left beside a library by a creation or key check write that stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Leftover {
    /// A database being created.
    Creating,
    /// That database's journal.
    CreatingJournal,
    /// A key check being written.
    WritingKeyCheck,
}

/// What a name in a library's folder is (spec 012).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NameKind {
    /// One of the library's five files.
    LibraryFile,
    /// One of this package's leftovers.
    Leftover(Leftover),
    /// The lease's file.
    Lease,
    /// Any other name: the app's.
    Other,
}

/// Every name in a library's folder, each in exactly one group, as raw names (spec 012, row L37).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct FolderContents {
    /// The library's files that are there.
    pub library_files: Vec<OsString>,
    /// This package's leftovers that are there, with their kind.
    pub leftovers: Vec<(OsString, Leftover)>,
    /// Whether the lease's file is there.
    pub lease: bool,
    /// Every other name, the app's.
    pub other: Vec<OsString>,
}

/// Every name in the folder of the library at `db`, sorted by [`LibraryPaths::kind`]. Lists the folder once, never
/// follows a link, opens no file and converts no name. A missing folder is `OpenError::File(NotFound)`.
pub fn folder(db: &Path) -> Result<FolderContents, OpenError> {
    let paths = LibraryPaths::of(db)?;
    let mut contents = FolderContents::default();
    for entry in fs::read_dir(paths.folder())? {
        let name = entry?.file_name();
        match paths.kind(&name) {
            NameKind::LibraryFile => contents.library_files.push(name),
            NameKind::Leftover(kind) => contents.leftovers.push((name, kind)),
            NameKind::Lease => contents.lease = true,
            NameKind::Other => contents.other.push(name),
        }
    }
    Ok(contents)
}

impl LibraryPaths {
    /// The paths for the database at `db`. `None` when `db` has no file name, so names no library.
    pub fn new(db: &Path) -> Option<LibraryPaths> {
        db.file_name()?;
        Some(LibraryPaths {
            db: db.to_path_buf(),
            journal: beside(db, "-journal"),
            wal: beside(db, "-wal"),
            shm: beside(db, "-shm"),
            key_check: beside(db, ".kchk"),
            lease: beside(db, ".lease"),
        })
    }

    /// As [`LibraryPaths::new`], with a path that names no library refused as not found.
    pub(crate) fn of(db: &Path) -> Result<LibraryPaths, OpenError> {
        LibraryPaths::new(db).ok_or(OpenError::NotFound)
    }

    /// The database.
    pub fn database(&self) -> &Path {
        &self.db
    }

    /// SQLite's rollback journal: `-journal` added to the database's name.
    pub fn journal(&self) -> &Path {
        &self.journal
    }

    /// SQLite's write-ahead log: `-wal` added to the database's name.
    pub fn log(&self) -> &Path {
        &self.wal
    }

    /// The log's index: `-shm` added to the database's name.
    pub fn log_index(&self) -> &Path {
        &self.shm
    }

    /// The key check: `.kchk` added to the database's name.
    pub fn key_check(&self) -> &Path {
        &self.key_check
    }

    /// The lease's file: `.lease` added to the database's name (spec 011). Neither a library file nor a leftover.
    pub fn lease(&self) -> &Path {
        &self.lease
    }

    /// What `file_name`, a name in the library's folder, is, compared as bytes: one of the library's files, a
    /// leftover, the lease's file, or anything else, which is the app's (vault format, "Names beside a library").
    pub fn kind(&self, file_name: &OsStr) -> NameKind {
        let name = file_name.as_encoded_bytes();
        let ours = |path: &Path| path.file_name().map(OsStr::as_encoded_bytes) == Some(name);
        if self.all().into_iter().any(ours) {
            NameKind::LibraryFile
        } else if ours(&self.lease) {
            NameKind::Lease
        } else if let Some(leftover) = self.leftover(file_name) {
            NameKind::Leftover(leftover)
        } else {
            NameKind::Other
        }
    }

    /// Which leftover `file_name`, a name in the library's folder, is, if any. Only the exact names this package makes
    /// count: the database's file name, a prefix, 16 lowercase hexadecimal digits, and for a database being created an
    /// optional `-journal`. The name is compared as bytes, never converted.
    pub fn leftover(&self, file_name: &OsStr) -> Option<Leftover> {
        let db = self.db.file_name()?.as_encoded_bytes();
        let rest = file_name.as_encoded_bytes().strip_prefix(db)?;
        let digits = |rest: &[u8]| -> Option<usize> {
            let suffix = rest.get(..SUFFIX_DIGITS)?;
            suffix
                .iter()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
                .then_some(SUFFIX_DIGITS)
        };
        if let Some(rest) = rest.strip_prefix(CREATING.as_bytes()) {
            let after = &rest[digits(rest)?..];
            return match after {
                b"" => Some(Leftover::Creating),
                b"-journal" => Some(Leftover::CreatingJournal),
                _ => None,
            };
        }
        if let Some(rest) = rest.strip_prefix(WRITING_KEY_CHECK.as_bytes()) {
            return (rest.len() == digits(rest)?).then_some(Leftover::WritingKeyCheck);
        }
        None
    }

    /// Every file that, if present, means a library is here.
    pub(crate) fn all(&self) -> [&Path; 5] {
        [
            &self.db,
            &self.journal,
            &self.wal,
            &self.shm,
            &self.key_check,
        ]
    }

    /// The folder the library lives in.
    pub fn folder(&self) -> &Path {
        match self.db.parent() {
            Some(p) if !p.as_os_str().is_empty() => p,
            _ => Path::new("."),
        }
    }
}

/// `db`'s path with `suffix` added to its file name.
pub(crate) fn beside(db: &Path, suffix: &str) -> PathBuf {
    let mut name: OsString = db.file_name().map(OsString::from).unwrap_or_default();
    name.push(suffix);
    db.with_file_name(name)
}

/// How the read-only check must open the database, chosen from the files beside it (plan Revision 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReadMode {
    /// No journal and no log: nothing can be pending, so read the database file alone, with no locks or side files.
    Immutable,
    /// A rollback journal is there: plain read-only, so SQLite reports one that must be rolled back.
    ReadOnly,
    /// A write-ahead log is there: read-only without writing its index.
    ReadOnlyShm,
    /// Read-only without locks, only to tell the journal formats apart (spec 010, research R1): never trusted for
    /// anything it reads, because it doesn't see a writer.
    NoLock,
}

pub(crate) fn read_mode(files: &LibraryPaths) -> ReadMode {
    if files.wal.exists() {
        ReadMode::ReadOnlyShm
    } else if files.journal.exists() {
        ReadMode::ReadOnly
    } else {
        ReadMode::Immutable
    }
}

/// A SQLite URI for the database, opened read-only in `mode`. Every byte but unreserved ones is percent-encoded, so
/// no character in the path is read as part of the URI.
pub(crate) fn read_uri(db: &Path, mode: ReadMode) -> Result<String, OpenError> {
    let path = path_bytes(db)?;
    let mut uri = String::from("file:");
    #[cfg(windows)]
    if path.get(1) == Some(&b':') {
        uri.push('/');
    }
    for &byte in &path {
        let byte = if cfg!(windows) && byte == b'\\' {
            b'/'
        } else {
            byte
        };
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri.push_str(match mode {
        ReadMode::Immutable => "?mode=ro&immutable=1",
        ReadMode::ReadOnly => "?mode=ro",
        ReadMode::ReadOnlyShm => "?mode=ro&readonly_shm=1",
        ReadMode::NoLock => "?mode=ro&nolock=1",
    });
    Ok(uri)
}

#[cfg(unix)]
fn path_bytes(db: &Path) -> Result<Vec<u8>, OpenError> {
    use std::os::unix::ffi::OsStrExt;
    Ok(db.as_os_str().as_bytes().to_vec())
}

#[cfg(not(unix))]
fn path_bytes(db: &Path) -> Result<Vec<u8>, OpenError> {
    db.to_str()
        .map(|s| s.as_bytes().to_vec())
        .ok_or(OpenError::File(io::ErrorKind::InvalidInput))
}

/// 16 random hexadecimal digits for a temporary name.
pub(crate) fn random_suffix() -> Result<String, OpenError> {
    let id =
        kafkade_crypt::LibraryId::generate().map_err(|_| OpenError::File(io::ErrorKind::Other))?;
    Ok(id.as_bytes()[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Syncs a folder, so a rename or link in it survives a crash. Folders can't be opened this way on Windows.
pub(crate) fn sync_folder(folder: &Path) -> io::Result<()> {
    #[cfg(unix)]
    File::open(folder)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = folder;
    Ok(())
}

/// Removes the regular files in the library's folder that are exactly this package's leftovers of one of `kinds`, as
/// [`LibraryPaths::leftover`] tells them. Never a library file, and never any other name.
pub(crate) fn remove_leftovers(files: &LibraryPaths, kinds: &[Leftover]) -> io::Result<()> {
    for entry in fs::read_dir(files.folder())? {
        let entry = entry?;
        let is_one = files
            .leftover(&entry.file_name())
            .is_some_and(|kind| kinds.contains(&kind));
        if is_one && entry.file_type()?.is_file() {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// A file operation that failed, and whether its one visible step (a rename or a link) had already happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Failed {
    pub(crate) error: OpenError,
    /// The new name was already in place when it failed: only the folder's sync or the cleanup after it failed.
    pub(crate) in_place: bool,
}

impl Failed {
    fn before(error: impl Into<OpenError>) -> Failed {
        Failed {
            error: error.into(),
            in_place: false,
        }
    }

    fn after(error: impl Into<OpenError>) -> Failed {
        Failed {
            error: error.into(),
            in_place: true,
        }
    }
}

impl From<Failed> for OpenError {
    fn from(failed: Failed) -> OpenError {
        failed.error
    }
}

/// Writes `bytes` to `target` so that a reader sees the old file or the new one, never part of one (research R7).
/// A failure says whether the new file was already in place.
pub(crate) fn write_in_one_step(
    files: &LibraryPaths,
    target: &Path,
    bytes: &[u8],
) -> Result<(), Failed> {
    remove_leftovers(files, &[Leftover::WritingKeyCheck]).map_err(Failed::before)?;
    let temporary = beside(
        &files.db,
        &format!(
            "{WRITING_KEY_CHECK}{}",
            random_suffix().map_err(Failed::before)?
        ),
    );
    let written = (|| -> io::Result<()> {
        let mut file = File::options()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        #[cfg(test)]
        tests::stop_point("after the temporary file")?;
        fs::rename(&temporary, target)
    })();
    if let Err(e) = written {
        let _ = fs::remove_file(&temporary);
        return Err(Failed::before(e));
    }
    #[cfg(test)]
    tests::stop_point("after the rename").map_err(Failed::after)?;
    sync_folder(files.folder()).map_err(Failed::after)
}

/// Puts `temporary` in place as `target` with a hard link, which fails if `target` exists, then removes the temporary
/// name and syncs the folder (spec 005, research R6). A failure says whether the link had happened (spec 010, R6).
pub(crate) fn link_into_place(
    files: &LibraryPaths,
    temporary: &Path,
    target: &Path,
) -> Result<(), Failed> {
    #[cfg(test)]
    tests::run_before_link();
    fs::hard_link(temporary, target).map_err(|e| {
        Failed::before(match e.kind() {
            io::ErrorKind::AlreadyExists => OpenError::AlreadyExists,
            kind => OpenError::File(kind),
        })
    })?;
    #[cfg(test)]
    tests::stop_point("linked").map_err(Failed::after)?;
    fs::remove_file(temporary).map_err(Failed::after)?;
    sync_folder(files.folder()).map_err(Failed::after)
}

/// A point an interruption check can stop at, in this crate's own unit tests only (spec 008). Does nothing in any
/// other build.
#[cfg(test)]
pub(crate) fn test_point(name: &'static str) {
    kafkade_testkit::interrupt::point(name);
}

#[cfg(not(test))]
pub(crate) fn test_point(_name: &'static str) {}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local! {
        static STOP_AT: Cell<Option<&'static str>> = const { Cell::new(None) };
        static BEFORE_LINK: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = const { std::cell::RefCell::new(None) };
        static AT_POINT: std::cell::RefCell<Option<(&'static str, Then)>> = const { std::cell::RefCell::new(None) };
    }

    /// What a test asks to run at a stop point.
    type Then = Box<dyn FnOnce()>;

    /// Runs `then` once, when this thread next reaches the stop point `name`: for a test where another holder acts part
    /// way through (spec 013).
    #[cfg(feature = "sqlcipher-tests")]
    pub(crate) fn at_point(name: &'static str, then: impl FnOnce() + 'static) {
        AT_POINT.with(|a| *a.borrow_mut() = Some((name, Box::new(then))));
    }

    /// Makes the step named `name` fail as if the process stopped there, until the returned guard is dropped.
    pub(crate) fn stop_at(name: &'static str) -> impl Drop {
        struct Guard;
        impl Drop for Guard {
            fn drop(&mut self) {
                STOP_AT.with(|s| s.set(None));
            }
        }
        STOP_AT.with(|s| s.set(Some(name)));
        Guard
    }

    /// A made-up two-step migration set for this crate's unit tests.
    #[cfg(feature = "sqlcipher-tests")]
    pub(crate) static TWO_STEPS: crate::MigrationSet = crate::MigrationSet::new(
        "test-widgets",
        &[
            crate::Migration {
                step: 1,
                name: "widgets",
                sql: "CREATE TABLE widget (id INTEGER PRIMARY KEY);",
            },
            crate::Migration {
                step: 2,
                name: "gadgets",
                sql: "CREATE TABLE gadget (id INTEGER PRIMARY KEY);",
            },
        ],
    );

    /// Runs `then` once, right before the next link into place on this thread: for a test where something else
    /// appears at the path while creating.
    #[cfg(feature = "sqlcipher-tests")]
    pub(crate) fn before_the_next_link(then: impl FnOnce() + 'static) {
        BEFORE_LINK.with(|b| *b.borrow_mut() = Some(Box::new(then)));
    }

    pub(crate) fn run_before_link() {
        if let Some(then) = BEFORE_LINK.with(|b| b.borrow_mut().take()) {
            then();
        }
    }

    pub(crate) fn stop_point(name: &'static str) -> io::Result<()> {
        // An interruption check in this crate's unit tests stops the process here (spec 008).
        kafkade_testkit::interrupt::point(name);
        let then = AT_POINT.with(|a| {
            let mut at = a.borrow_mut();
            if at.as_ref().is_some_and(|(n, _)| *n == name) {
                at.take().map(|(_, then)| then)
            } else {
                None
            }
        });
        if let Some(then) = then {
            then();
        }
        if STOP_AT.with(|s| s.get()) == Some(name) {
            Err(io::Error::other("stopped here by a test"))
        } else {
            Ok(())
        }
    }

    pub(crate) struct Folder(pub(crate) PathBuf);

    impl Folder {
        pub(crate) fn new() -> Folder {
            let path = std::env::temp_dir()
                .join(format!("kafkade-store-unit-{}", random_suffix().unwrap()));
            fs::create_dir(&path).unwrap();
            Folder(path)
        }

        pub(crate) fn files(&self) -> LibraryPaths {
            LibraryPaths::new(&self.0.join("library.db")).unwrap()
        }

        pub(crate) fn names(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(&self.0)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_files_are_named_after_the_database() {
        let files = LibraryPaths::new(Path::new("/data/library.db")).unwrap();
        assert_eq!(files.database(), Path::new("/data/library.db"));
        assert_eq!(files.journal(), Path::new("/data/library.db-journal"));
        assert_eq!(files.log(), Path::new("/data/library.db-wal"));
        assert_eq!(files.log_index(), Path::new("/data/library.db-shm"));
        assert_eq!(files.key_check(), Path::new("/data/library.db.kchk"));
        assert_eq!(files.folder(), Path::new("/data"));
        assert_eq!(
            LibraryPaths::new(Path::new("library.db")).unwrap().folder(),
            Path::new(".")
        );
        assert!(LibraryPaths::new(Path::new("/")).is_none());
        assert_eq!(LibraryPaths::of(Path::new("/")), Err(OpenError::NotFound));
    }

    #[test]
    fn the_read_mode_follows_the_files_present() {
        let folder = Folder::new();
        let files = folder.files();
        fs::write(&files.db, b"x").unwrap();
        assert_eq!(read_mode(&files), ReadMode::Immutable);
        fs::write(&files.journal, b"").unwrap();
        assert_eq!(read_mode(&files), ReadMode::ReadOnly);
        fs::write(&files.wal, b"").unwrap();
        assert_eq!(read_mode(&files), ReadMode::ReadOnlyShm);
    }

    #[test]
    #[cfg(unix)]
    fn uris_escape_everything_but_unreserved_bytes() {
        let uri = read_uri(Path::new("/a b/c?d#e%f/lib.db"), ReadMode::Immutable).unwrap();
        assert_eq!(uri, "file:/a%20b/c%3Fd%23e%25f/lib.db?mode=ro&immutable=1");
        assert!(
            read_uri(Path::new("x.db"), ReadMode::ReadOnlyShm)
                .unwrap()
                .ends_with("x.db?mode=ro&readonly_shm=1")
        );
    }

    #[test]
    fn a_hard_link_never_replaces_a_file() {
        let folder = Folder::new();
        let files = folder.files();
        let temporary = folder.0.join("library.db.creating-0");
        fs::write(&temporary, b"new").unwrap();
        fs::write(&files.db, b"old").unwrap();
        assert_eq!(
            link_into_place(&files, &temporary, &files.db).map_err(OpenError::from),
            Err(OpenError::AlreadyExists)
        );
        assert_eq!(fs::read(&files.db).unwrap(), b"old");
        fs::remove_file(&files.db).unwrap();
        link_into_place(&files, &temporary, &files.db).unwrap();
        assert_eq!(fs::read(&files.db).unwrap(), b"new");
        assert_eq!(folder.names(), ["library.db"]);
    }

    #[test]
    fn leftovers_are_only_this_package_s_own_temporary_names() {
        let folder = Folder::new();
        let files = folder.files();
        for name in [
            "library.db",
            "library.db.kchk",
            "library.db.creating-0123456789abcdef",
            "library.db.creating-0123456789abcdef-journal",
            "library.db.creating-ab",
            "library.db.kchk.tmp-0123456789abcdef",
            "other.db.creating-0123456789abcdef",
            "library.db-wal",
        ] {
            fs::write(folder.0.join(name), b"x").unwrap();
        }
        fs::create_dir(folder.0.join("library.db.creating-fedcba9876543210")).unwrap();
        remove_leftovers(&files, &[Leftover::Creating, Leftover::CreatingJournal]).unwrap();
        assert_eq!(
            folder.names(),
            [
                "library.db",
                "library.db-wal",
                "library.db.creating-ab",
                "library.db.creating-fedcba9876543210",
                "library.db.kchk",
                "library.db.kchk.tmp-0123456789abcdef",
                "other.db.creating-0123456789abcdef",
            ]
        );
    }

    #[test]
    fn only_the_exact_generated_names_are_leftovers() {
        let files = LibraryPaths::new(Path::new("/data/library.db")).unwrap();
        let kind = |name: &str| files.leftover(OsStr::new(name));
        assert_eq!(
            kind("library.db.creating-0123456789abcdef"),
            Some(Leftover::Creating)
        );
        assert_eq!(
            kind("library.db.creating-0123456789abcdef-journal"),
            Some(Leftover::CreatingJournal)
        );
        assert_eq!(
            kind("library.db.kchk.tmp-0123456789abcdef"),
            Some(Leftover::WritingKeyCheck)
        );
        for name in [
            "library.db",
            "library.db-journal",
            "library.db-wal",
            "library.db-shm",
            "library.db.kchk",
            "library.db.creating-",
            "library.db.creating-archive",
            "library.db.creating-0123456789abcde",
            "library.db.creating-0123456789abcdef0",
            "library.db.creating-0123456789ABCDEF",
            "library.db.creating-0123456789abcdef-wal",
            "library.db.kchk.tmp-0123456789abcdef-journal",
            "library.db2.creating-0123456789abcdef",
            "other.db.creating-0123456789abcdef",
        ] {
            assert_eq!(kind(name), None, "{name}");
        }
    }

    /// Spec 008, T004: the interruption check's child runs this unit test again by its name, inside this crate's
    /// unit-test binary, and the parent alone runs the setup.
    #[test]
    fn an_interruption_check_reaches_this_crate_s_unit_tests() {
        use kafkade_testkit::interrupt::{self, Interruption};
        let summary = Interruption::new()
            .setup(|dir| fs::write(dir.join("before"), b"made-up").unwrap())
            .operation(|dir| {
                interrupt::point("before the write");
                fs::write(dir.join("after"), b"made-up").unwrap();
            })
            .check(|dir, _| {
                if dir.join("before").exists() {
                    Ok(())
                } else {
                    Err("no-setup")
                }
            })
            .marker("KTKSTOREUNIT0001")
            .expect_points(&["before the write"])
            .run(&kafkade_testkit::this_test!());
        assert_eq!(summary.points, 1);
    }

    /// FR-019: an interrupted write leaves the old file or the new one, whole.
    mod key_check_write {
        use super::*;

        #[test]
        fn a_write_stopped_before_the_rename_leaves_the_old_file() {
            let folder = Folder::new();
            let files = folder.files();
            fs::write(&files.key_check, b"old").unwrap();
            let _stop = stop_at("after the temporary file");
            assert!(write_in_one_step(&files, &files.key_check, b"new").is_err());
            assert_eq!(fs::read(&files.key_check).unwrap(), b"old");
            assert_eq!(folder.names(), ["library.db.kchk"]);
        }

        #[test]
        fn a_write_stopped_after_the_rename_leaves_the_new_file() {
            let folder = Folder::new();
            let files = folder.files();
            fs::write(&files.key_check, b"old").unwrap();
            let _stop = stop_at("after the rename");
            assert!(write_in_one_step(&files, &files.key_check, b"new").is_err());
            assert_eq!(fs::read(&files.key_check).unwrap(), b"new");
            assert_eq!(folder.names(), ["library.db.kchk"]);
        }

        #[test]
        fn a_leftover_temporary_file_is_removed_by_the_next_write() {
            let folder = Folder::new();
            let files = folder.files();
            fs::write(
                folder.0.join("library.db.kchk.tmp-0123456789abcdef"),
                b"partial",
            )
            .unwrap();
            fs::write(folder.0.join("library.db.kchk.tmp-00"), b"not ours").unwrap();
            write_in_one_step(&files, &files.key_check, b"new").unwrap();
            assert_eq!(
                folder.names(),
                ["library.db.kchk", "library.db.kchk.tmp-00"]
            );
        }
    }
}

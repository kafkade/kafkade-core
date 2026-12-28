//! The library's files: their names, how the read-only check must read them, the plain-header check, and writes that
//! happen in one step (spec 005, data model "The library's files", research R5 to R7).

use crate::outcome::OpenError;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// The database and the files SQLite and this package keep beside it.
#[derive(Debug)]
pub(crate) struct LibraryFiles {
    pub(crate) db: PathBuf,
    pub(crate) journal: PathBuf,
    pub(crate) wal: PathBuf,
    pub(crate) shm: PathBuf,
    pub(crate) key_check: PathBuf,
}

impl LibraryFiles {
    /// The files for the database at `db`. A path without a file name names no library.
    pub(crate) fn new(db: &Path) -> Result<LibraryFiles, OpenError> {
        if db.file_name().is_none() {
            return Err(OpenError::NotFound);
        }
        Ok(LibraryFiles {
            db: db.to_path_buf(),
            journal: beside(db, "-journal"),
            wal: beside(db, "-wal"),
            shm: beside(db, "-shm"),
            key_check: beside(db, ".kchk"),
        })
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
    pub(crate) fn folder(&self) -> &Path {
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
}

pub(crate) fn read_mode(files: &LibraryFiles) -> ReadMode {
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

/// What the first bytes of a database file say about it (research R5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Start {
    /// The file is empty.
    Empty,
    /// An unencrypted SQLite database.
    PlainSqlite,
    /// Anything else, treated as encrypted.
    Other,
}

const PLAIN_HEADER: &[u8; 16] = b"SQLite format 3\0";

pub(crate) fn read_start(db: &Path) -> io::Result<Start> {
    let mut file = File::open(db)?;
    let mut start = [0u8; 16];
    let mut read = 0;
    while read < start.len() {
        match file.read(&mut start[read..])? {
            0 => break,
            n => read += n,
        }
    }
    Ok(match read {
        0 => Start::Empty,
        16 if &start == PLAIN_HEADER => Start::PlainSqlite,
        _ => Start::Other,
    })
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

/// Removes the files in the library's folder whose names start with the database's name followed by `marker`. Used
/// only for this package's own temporary names, which are never a library, a journal or a key check.
pub(crate) fn remove_leftovers(files: &LibraryFiles, marker: &str) -> io::Result<()> {
    let Some(name) = files.db.file_name() else {
        return Ok(());
    };
    let mut prefix = name.to_os_string();
    prefix.push(marker);
    let prefix = prefix.to_string_lossy().into_owned();
    for entry in fs::read_dir(files.folder())? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with(&prefix) && entry.file_type()?.is_file()
        {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// Writes `bytes` to `target` so that a reader sees the old file or the new one, never part of one (research R7).
pub(crate) fn write_in_one_step(
    files: &LibraryFiles,
    target: &Path,
    bytes: &[u8],
) -> Result<(), OpenError> {
    const MARKER: &str = ".kchk.tmp-";
    remove_leftovers(files, MARKER)?;
    let temporary = beside(&files.db, &format!("{MARKER}{}", random_suffix()?));
    let written = (|| -> io::Result<()> {
        let mut file = File::options()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        #[cfg(test)]
        tests::stop_point("after the temporary file")?;
        fs::rename(&temporary, target)?;
        #[cfg(test)]
        tests::stop_point("after the rename")?;
        sync_folder(files.folder())
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    Ok(written?)
}

/// Puts `temporary` in place as `target` with a hard link, which fails if `target` exists, then removes the temporary
/// name (research R6).
pub(crate) fn link_into_place(
    files: &LibraryFiles,
    temporary: &Path,
    target: &Path,
) -> Result<(), OpenError> {
    fs::hard_link(temporary, target).map_err(|e| match e.kind() {
        io::ErrorKind::AlreadyExists => OpenError::AlreadyExists,
        kind => OpenError::File(kind),
    })?;
    fs::remove_file(temporary)?;
    sync_folder(files.folder())?;
    Ok(())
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

    pub(crate) fn stop_point(name: &'static str) -> io::Result<()> {
        // An interruption check in this crate's unit tests stops the process here (spec 008).
        kafkade_testkit::interrupt::point(name);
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

        pub(crate) fn files(&self) -> LibraryFiles {
            LibraryFiles::new(&self.0.join("library.db")).unwrap()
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
        let files = LibraryFiles::new(Path::new("/data/library.db")).unwrap();
        assert_eq!(files.journal, Path::new("/data/library.db-journal"));
        assert_eq!(files.wal, Path::new("/data/library.db-wal"));
        assert_eq!(files.shm, Path::new("/data/library.db-shm"));
        assert_eq!(files.key_check, Path::new("/data/library.db.kchk"));
        assert_eq!(
            LibraryFiles::new(Path::new("library.db")).unwrap().folder(),
            Path::new(".")
        );
        assert!(LibraryFiles::new(Path::new("/")).is_err());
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
    fn the_start_of_a_file_tells_empty_and_plain_apart() {
        let folder = Folder::new();
        let path = folder.0.join("f");
        fs::write(&path, b"").unwrap();
        assert_eq!(read_start(&path).unwrap(), Start::Empty);
        fs::write(&path, b"SQLite format 3\0and more").unwrap();
        assert_eq!(read_start(&path).unwrap(), Start::PlainSqlite);
        fs::write(&path, b"SQLite format 3").unwrap();
        assert_eq!(read_start(&path).unwrap(), Start::Other);
        fs::write(&path, [0x5a; 4096]).unwrap();
        assert_eq!(read_start(&path).unwrap(), Start::Other);
        assert_eq!(
            read_start(&folder.0.join("missing")).unwrap_err().kind(),
            io::ErrorKind::NotFound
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
            link_into_place(&files, &temporary, &files.db),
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
            "library.db.creating-ab",
            "other.db.creating-ab",
            "library.db-wal",
        ] {
            fs::write(folder.0.join(name), b"x").unwrap();
        }
        remove_leftovers(&files, ".creating-").unwrap();
        assert_eq!(
            folder.names(),
            [
                "library.db",
                "library.db-wal",
                "library.db.kchk",
                "other.db.creating-ab"
            ]
        );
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
            fs::write(folder.0.join("library.db.kchk.tmp-00"), b"partial").unwrap();
            write_in_one_step(&files, &files.key_check, b"new").unwrap();
            assert_eq!(folder.names(), ["library.db.kchk"]);
        }
    }
}

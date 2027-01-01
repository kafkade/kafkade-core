//! Removing a library: its library files and leftovers, then its lease's file, then, if asked, its folder (spec 013;
//! vault format, "Removing" and rows L39 to L45).

use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

use crate::files::{LibraryPaths, sync_folder};
use crate::lease::Lease;

/// Whether [`remove`] also removes the library's folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FolderChoice {
    /// Leave the folder, whatever is in it.
    Keep,
    /// Remove the folder after the lease's file, only if it is then empty (spec 013, D1).
    RemoveIfEmpty,
}

/// What [`remove`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Removed {
    /// Whether any of the library's files was there to remove. `false` is "there was no library".
    pub library: bool,
    /// What happened to the lease's file.
    pub lease_file: LeaseFile,
    /// What happened to the folder.
    pub folder: FolderOutcome,
}

/// What happened to the lease's file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LeaseFile {
    /// Removed, last of the store's names.
    Removed,
    /// Left in place: another process took the lease before it could go (on Windows), or the path no longer named the
    /// file this lease held.
    Kept,
}

/// What happened to the library's folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FolderOutcome {
    /// Removed: nothing else was in it.
    Removed,
    /// Left in place, for this reason, such as [`io::ErrorKind::DirectoryNotEmpty`].
    Kept(io::ErrorKind),
    /// The app asked to keep it.
    NotAsked,
}

/// Why [`remove`] stopped or didn't start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RemoveError {
    /// The lease given is held shared. Nothing changed; the lease was let go.
    NotExclusive,
    /// This name couldn't be removed. Every name before it is gone, nothing after it was touched, and the lease was
    /// let go. Removing again, once the cause is fixed, continues.
    Stopped {
        /// The kind of name.
        at: RemovedName,
        /// Why, as the system reported it. On Windows, a file another process has open is
        /// [`io::ErrorKind::ResourceBusy`].
        cause: io::ErrorKind,
    },
}

/// The kind of name a removal stopped at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RemovedName {
    /// The database.
    Database,
    /// Its write-ahead log.
    Log,
    /// The log's index.
    LogIndex,
    /// Its rollback journal.
    Journal,
    /// The key check.
    KeyCheck,
    /// One of the store's leftovers.
    Leftover,
    /// The lease's file.
    LeaseFile,
}

impl fmt::Display for RemovedName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            RemovedName::Database => "the database",
            RemovedName::Log => "the write-ahead log",
            RemovedName::LogIndex => "the log's index",
            RemovedName::Journal => "the rollback journal",
            RemovedName::KeyCheck => "the key check",
            RemovedName::Leftover => "a leftover",
            RemovedName::LeaseFile => "the lease's file",
        })
    }
}

impl fmt::Display for RemoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RemoveError::NotExclusive => {
                f.write_str("removing a library needs its lease held exclusively")
            }
            RemoveError::Stopped { at, cause } => write!(f, "removing stopped at {at}: {cause}"),
        }
    }
}

impl std::error::Error for RemoveError {}

impl fmt::Display for Removed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.library {
            "library removed"
        } else {
            "no library"
        })?;
        match self.lease_file {
            LeaseFile::Removed => f.write_str(", lease's file removed")?,
            LeaseFile::Kept => f.write_str(", lease's file kept")?,
        }
        match self.folder {
            FolderOutcome::Removed => f.write_str(", folder removed"),
            FolderOutcome::Kept(reason) => write!(f, ", folder kept: {reason}"),
            FolderOutcome::NotAsked => Ok(()),
        }
    }
}

/// Removes the library at the path `lease` holds: the database, its write-ahead log, the log's index and its rollback
/// journal, the key check, the leftovers, then the lease's file, and then, with [`FolderChoice::RemoveIfEmpty`], the
/// folder if nothing else is in it. Never any other name, never through a link, and never a database opened or a key
/// needed.
///
/// `lease` must be held exclusively; the removal takes the library's path from it, and consumes it. Hold it from
/// before the app removes its own files beside the library, after closing every connection to the library.
pub fn remove(lease: Lease, folder: FolderChoice) -> Result<Removed, RemoveError> {
    if !lease.is_exclusive() {
        return Err(RemoveError::NotExclusive);
    }
    let paths = LibraryPaths::new(lease.database()).ok_or(RemoveError::Stopped {
        at: RemovedName::Database,
        cause: io::ErrorKind::InvalidInput,
    })?;

    // The database first, so nothing left after a stop opens; then its journal files and the key check, while any of
    // which remains creating is refused (research R1).
    let mut library = false;
    for (path, name, point) in [
        (
            paths.database(),
            RemovedName::Database,
            "removing the database",
        ),
        (paths.log(), RemovedName::Log, "removing the log"),
        (
            paths.log_index(),
            RemovedName::LogIndex,
            "removing the log index",
        ),
        (
            paths.journal(),
            RemovedName::Journal,
            "removing the journal",
        ),
        (
            paths.key_check(),
            RemovedName::KeyCheck,
            "removing the key check",
        ),
    ] {
        stop_point(point).map_err(stopped(name))?;
        library |= remove_name(path).map_err(stopped(name))?;
    }

    stop_point("removing the leftovers").map_err(stopped(RemovedName::Leftover))?;
    remove_leftovers(&paths).map_err(stopped(RemovedName::Leftover))?;
    sync_folder(paths.folder()).map_err(stopped(RemovedName::Leftover))?;

    let (lease_file, still_held) = remove_lease_file(lease, &paths)?;

    let folder = match folder {
        FolderChoice::Keep => FolderOutcome::NotAsked,
        FolderChoice::RemoveIfEmpty => remove_folder(paths.folder()),
    };
    // On Linux and macOS the lease is let go last, after the folder (research R2).
    drop(still_held);
    Ok(Removed {
        library,
        lease_file,
        folder,
    })
}

/// The lease's file, last. On Linux and macOS it goes while the lease still holds it, so whoever takes the lease next
/// takes it on a new file, and the lease comes back to be let go after the folder; on Windows, where a held file can't
/// be removed, the lease is let go first, and a file another process opened in between stays (research R2).
fn remove_lease_file(
    lease: Lease,
    paths: &LibraryPaths,
) -> Result<(LeaseFile, Option<Lease>), RemoveError> {
    let path = paths.lease();
    if cfg!(windows) {
        drop(lease);
        stop_point("removing the lease file").map_err(stopped(RemovedName::LeaseFile))?;
        return match fs::remove_file(path) {
            Ok(()) => Ok((LeaseFile::Removed, None)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok((LeaseFile::Removed, None)),
            Err(e) if kind(&e) == io::ErrorKind::ResourceBusy => Ok((LeaseFile::Kept, None)),
            Err(e) => Err(stopped(RemovedName::LeaseFile)(e)),
        };
    }
    stop_point("removing the lease file").map_err(stopped(RemovedName::LeaseFile))?;
    if !lease.is_at(path).map_err(stopped(RemovedName::LeaseFile))? {
        return Ok((LeaseFile::Kept, Some(lease)));
    }
    match fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(stopped(RemovedName::LeaseFile)(e)),
    }
    sync_folder(paths.folder()).map_err(stopped(RemovedName::LeaseFile))?;
    Ok((LeaseFile::Removed, Some(lease)))
}

/// The folder, only if it is empty; not removing it is a result, not an error (research R4).
fn remove_folder(folder: &Path) -> FolderOutcome {
    let removed = stop_point("removing the folder").and_then(|()| fs::remove_dir(folder));
    match removed {
        Ok(()) => {
            if let Some(parent) = folder.parent().filter(|p| !p.as_os_str().is_empty()) {
                let _ = sync_folder(parent);
            }
            FolderOutcome::Removed
        }
        Err(e) => FolderOutcome::Kept(kind(&e)),
    }
}

/// Removes every name in the library's folder that is exactly one of the store's leftovers: a file or a link, never
/// what a link points to. A folder with such a name stops the removal.
fn remove_leftovers(paths: &LibraryPaths) -> io::Result<()> {
    for entry in fs::read_dir(paths.folder())? {
        let entry = entry?;
        if paths.leftover(&entry.file_name()).is_some() {
            remove_name(&entry.path())?;
        }
    }
    Ok(())
}

/// Removes `path` if it is there, as a file or a link, never following it. Whether it was there.
fn remove_name(path: &Path) -> io::Result<bool> {
    let found = match fs::symlink_metadata(path) {
        Ok(found) => found,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    if found.is_dir() {
        return Err(io::ErrorKind::IsADirectory.into());
    }
    fs::remove_file(path)?;
    Ok(true)
}

/// What a failure at `at` reports.
fn stopped(at: RemovedName) -> impl Fn(io::Error) -> RemoveError {
    move |e| RemoveError::Stopped {
        at,
        cause: kind(&e),
    }
}

/// An error's kind, with Windows' sharing and lock violations as busy, whatever the standard library calls them.
fn kind(e: &io::Error) -> io::ErrorKind {
    #[cfg(windows)]
    if matches!(e.raw_os_error(), Some(32 | 33)) {
        return io::ErrorKind::ResourceBusy;
    }
    e.kind()
}

#[cfg(test)]
fn stop_point(name: &'static str) -> io::Result<()> {
    crate::files::tests::stop_point(name)
}

#[cfg(not(test))]
fn stop_point(_name: &'static str) -> io::Result<()> {
    Ok(())
}

#[cfg(all(test, feature = "sqlcipher-tests"))]
mod tests {
    use super::*;
    use crate::files::tests::{Folder, TWO_STEPS, stop_at};
    use crate::{CreateError, Database, OpenError, Provider, create, inspect};
    use kafkade_crypt::{AppId, DatabaseKey};
    use kafkade_testkit::interrupt::{Interruption, Stop};
    use std::time::Duration;

    const KEY: [u8; 32] = [7; 32];
    const LEFTOVER: &str = "library.db.kchk.tmp-0123456789abcdef";

    /// Every point a removal passes with `FolderChoice::Keep`, in order, as the kill test counts them.
    const POINTS: [&str; 7] = [
        "removing the database",
        "removing the log",
        "removing the log index",
        "removing the journal",
        "removing the key check",
        "removing the leftovers",
        "removing the lease file",
    ];

    fn app() -> AppId {
        AppId::new("test-app").unwrap()
    }

    fn key() -> DatabaseKey {
        DatabaseKey::from_bytes(&KEY)
    }

    /// A library at its last step, with its key check, and a leftover beside it.
    fn library(dir: &Path) {
        let db = dir.join("library.db");
        drop(create(&db, &key(), &app(), Provider::OpenSsl, &TWO_STEPS, 2).unwrap());
        fs::write(dir.join(LEFTOVER), b"made-up leftover").unwrap();
    }

    fn take(db: &Path) -> Lease {
        Lease::exclusive(db, Duration::ZERO).unwrap()
    }

    /// The store's names in `dir`: library files, leftovers and the lease's file. Leaves out the interruption
    /// check's own `tmp` folder.
    fn store_names(dir: &Path) -> Vec<String> {
        let paths = LibraryPaths::new(&dir.join("library.db")).unwrap();
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .filter(|n| n != "tmp")
            .filter(|n| !matches!(paths.kind(n), crate::NameKind::Other))
            .map(|n| n.to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// What a removal stopped anywhere must leave (research R1, data-model.md's states): the library as it was if
    /// nothing was removed yet, and otherwise nothing that opens; creating refused while a library file remains; and
    /// one more removal that finishes.
    fn left_as_it_should(dir: &Path, untouched: bool) -> Result<(), &'static str> {
        let db = dir.join("library.db");
        let found = inspect(&db, &key(), &app(), Provider::OpenSsl).map_err(|_| "cant-inspect")?;
        let opens = matches!(
            found.database,
            Database::Readable(_) | Database::NeedsRepair(_)
        );
        if opens && !untouched {
            return Err("a-library-that-opens");
        }
        if untouched && !opens {
            return Err("the-untouched-library-doesnt-open");
        }
        if found.present.any_library_file() {
            match create(&db, &key(), &app(), Provider::OpenSsl, &TWO_STEPS, 2) {
                Err(CreateError::NotCreated(OpenError::AlreadyExists)) => {}
                _ => return Err("creating-wasnt-refused"),
            }
        }
        let lease = Lease::exclusive(&db, Duration::ZERO).map_err(|_| "cant-take-the-lease")?;
        remove(lease, FolderChoice::Keep).map_err(|_| "removing-again-failed")?;
        if !store_names(dir).is_empty() {
            return Err("store-names-left-after-removing-again");
        }
        Ok(())
    }

    /// FR-003, SC-002 and row L41: a removal killed at every point, and one that finished, never leaves a library that
    /// opens, and removing again finishes.
    #[test]
    fn a_killed_removal_never_leaves_a_library_that_opens() {
        Interruption::new()
            .setup(library)
            .operation(|dir| {
                remove(take(&dir.join("library.db")), FolderChoice::Keep).unwrap();
            })
            .check(|dir, stop| match stop {
                Stop::Point(label) => left_as_it_should(dir, label == "removing the database#1"),
                Stop::Finished => left_as_it_should(dir, false),
                _ => Err("an-unexpected-stop"),
            })
            .secret(&KEY)
            .may_be_empty()
            .expect_points(&POINTS)
            .run(&kafkade_testkit::this_test!());
    }

    /// FR-005, SC-003 and row L43: another take at each step of a removal, in this process, never makes a second
    /// holder. While the remover holds the lease the take is busy; once the remover has let go of the lease's file (on
    /// Windows, just before removing it), the take holds the file at the path, and that file, and so the folder, stay.
    #[test]
    fn a_take_at_each_step_never_makes_two_holders() {
        use crate::LeaseError;
        use crate::files::tests::at_point;
        use std::cell::RefCell;
        use std::rc::Rc;

        let points = POINTS.iter().copied().chain(["removing the folder"]);
        for point in points {
            let folder = Folder::new();
            library(&folder.0);
            let db = folder.0.join("library.db");
            let lease_path = folder.0.join("library.db.lease");
            let got: Rc<RefCell<Option<Result<Lease, LeaseError>>>> = Rc::default();
            let (db_then, got_then) = (db.clone(), Rc::clone(&got));
            at_point(point, move || {
                *got_then.borrow_mut() = Some(Lease::exclusive(&db_then, Duration::ZERO));
            });

            let removed = remove(take(&db), FolderChoice::RemoveIfEmpty).unwrap();

            let taken = got.borrow_mut().take().expect("the point was reached");
            let let_go = point == "removing the folder"
                || (cfg!(windows) && point == "removing the lease file");
            if let_go {
                let lease = taken.unwrap_or_else(|e| panic!("{point}: {e:?}"));
                assert!(lease.is_at(&lease_path).unwrap(), "{point}: a removed file");
                assert!(matches!(removed.folder, FolderOutcome::Kept(_)), "{point}");
                if point == "removing the lease file" {
                    assert_eq!(removed.lease_file, LeaseFile::Kept, "{point}");
                }
            } else {
                assert_eq!(taken.err(), Some(LeaseError::Busy), "{point}");
                assert_eq!(removed.lease_file, LeaseFile::Removed, "{point}");
                assert_eq!(removed.folder, FolderOutcome::Removed, "{point}");
            }
        }
    }

    /// FR-006 and research R5: a failure injected before each step stops there, with that step's kind of name; every
    /// name before it is gone, and it and every name after it are left.
    #[test]
    fn every_injected_failure_stops_at_its_name() {
        let cases: [(&str, RemovedName, &str); 4] = [
            ("removing the database", RemovedName::Database, "library.db"),
            (
                "removing the key check",
                RemovedName::KeyCheck,
                "library.db.kchk",
            ),
            ("removing the leftovers", RemovedName::Leftover, LEFTOVER),
            (
                "removing the lease file",
                RemovedName::LeaseFile,
                "library.db.lease",
            ),
        ];
        for (at, (point, name, first_left)) in cases.into_iter().enumerate() {
            let folder = Folder::new();
            library(&folder.0);
            let db = folder.0.join("library.db");
            let result = {
                let _stop = stop_at(point);
                remove(take(&db), FolderChoice::Keep)
            };
            match result {
                Err(RemoveError::Stopped { at: stopped, .. }) => {
                    assert_eq!(stopped, name, "{point}")
                }
                other => panic!("{point}: {other:?}"),
            }
            let left = store_names(&folder.0);
            assert!(left.iter().any(|n| n == first_left), "{point}: {left:?}");
            for (_, _, earlier) in &cases[..at] {
                assert!(
                    !left.iter().any(|n| n == earlier),
                    "{point}: {earlier} is still there"
                );
            }
        }
    }
}

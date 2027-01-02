//! The lease on a library's path: a hold, between processes on one device, that lets one at a time decide about the
//! library (spec 011, D4; vault format, rows L32 to L36).

use std::fmt;
use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::files::LibraryPaths;

/// The longest pause between two tries.
const LONGEST_PAUSE: Duration = Duration::from_millis(50);

/// A hold on a library's path, across processes on one device, through the system's lock on the lease's file
/// (`.lease` added to the database's name). Released when dropped, or when the process ends for any reason.
///
/// Hold it exclusively while inspecting, creating, repairing or removing the library, and shared while the library is
/// open. It needs no key and reads no library file. One `Lease` per path per process: a second one in the same process
/// waits for the first, as another process would. Only [`remove`](crate::remove), under this lease held exclusively,
/// removes the lease's file; nothing else may, nor the library's folder, while another process may hold it. On Windows, file locks are mandatory: while it is held exclusively, the lease's file,
/// which is always empty, can't be read.
pub struct Lease {
    _file: File,
    database: PathBuf,
    mode: Mode,
}

impl fmt::Debug for Lease {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Lease")
    }
}

/// Why a lease wasn't taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LeaseError {
    /// Another holder kept it past the wait.
    Busy,
    /// The lease's file couldn't be opened or created, such as when the folder is missing (`NotFound`). Nothing was
    /// created but, at most, the empty lease file.
    File(io::ErrorKind),
}

impl fmt::Display for LeaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LeaseError::Busy => f.write_str("another holder has the library's lease"),
            LeaseError::File(kind) => write!(f, "the lease's file: {kind}"),
        }
    }
}

impl std::error::Error for LeaseError {}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Exclusive,
    Shared,
}

impl Lease {
    /// Holds the library's path exclusively: for inspecting, creating, repairing and removing. Tries, then waits up to
    /// `wait`; zero tries once, and a wait too large to add to the clock, such as `Duration::MAX`, is a year. `db` is
    /// the database's path, as [`inspect`](crate::inspect) takes it.
    pub fn exclusive(db: &Path, wait: Duration) -> Result<Lease, LeaseError> {
        take(db, wait, Mode::Exclusive)
    }

    /// Holds it shared with other shared holders: while the library is open. An exclusive holder waits for it.
    pub fn shared(db: &Path, wait: Duration) -> Result<Lease, LeaseError> {
        take(db, wait, Mode::Shared)
    }

    /// Whether this lease is held exclusively (spec 013, research R6).
    pub(crate) fn is_exclusive(&self) -> bool {
        self.mode == Mode::Exclusive
    }

    /// The database path this lease was taken for.
    pub(crate) fn database(&self) -> &Path {
        &self.database
    }

    /// Whether the file this lease holds is still the one at `path`, the lease's file (research R2).
    pub(crate) fn is_at(&self, path: &Path) -> io::Result<bool> {
        still_at(&self._file, path)
    }
}

fn take(db: &Path, wait: Duration, mode: Mode) -> Result<Lease, LeaseError> {
    let paths = LibraryPaths::new(db).ok_or(LeaseError::File(io::ErrorKind::NotFound))?;
    let path = paths.lease();
    // A wait too large to add to the clock is treated as a year, so it never panics.
    let now = Instant::now();
    let deadline = now
        .checked_add(wait)
        .unwrap_or_else(|| now + Duration::from_secs(365 * 24 * 60 * 60));
    let mut pause = Duration::from_millis(1);
    loop {
        // What to report if the wait runs out now: busy, unless the last try was refused in a way that may last.
        let mut refused = None;
        match open(path) {
            Ok(file) => {
                tests::between_open_and_lock();
                let locked = match mode {
                    Mode::Exclusive => file.try_lock(),
                    Mode::Shared => file.try_lock_shared(),
                };
                match locked {
                    // A lease is only ever held on the file at the path (spec 011, research R5).
                    Ok(()) if still_at(&file, path).map_err(|e| LeaseError::File(e.kind()))? => {
                        return Ok(Lease {
                            _file: file,
                            database: db.to_path_buf(),
                            mode,
                        });
                    }
                    Ok(()) | Err(TryLockError::WouldBlock) => {}
                    Err(TryLockError::Error(e)) => return Err(LeaseError::File(e.kind())),
                }
            }
            // Another process has the lease's file open in a way that shuts this one out, such as while removing it:
            // as busy, for now (spec 013, research R2).
            Err(e) if in_use(&e) => {}
            // On Windows, a file or folder being deleted refuses opening as "access denied" until the deletion ends,
            // and then the folder may be gone. A real denial lasts: it is reported when the wait runs out.
            Err(e) if being_deleted(&e) => refused = Some(open_error(&e, paths.folder())),
            Err(e) => return Err(LeaseError::File(open_error(&e, paths.folder()))),
        }
        let now = Instant::now();
        if now >= deadline {
            return Err(refused.map_or(LeaseError::Busy, LeaseError::File));
        }
        std::thread::sleep(pause.min(deadline - now));
        pause = (pause * 2).min(LONGEST_PAUSE);
    }
}

/// Opens the lease's file, creating it empty if it isn't there. Never truncates or writes it, and never creates the
/// folder.
fn open(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ | FILE_SHARE_WRITE, without FILE_SHARE_DELETE: the file can't be removed or renamed while
        // it is open.
        options.share_mode(0x1 | 0x2);
    }
    options.open(path)
}

/// Whether opening the lease's file failed only because another process has it open in a way that shuts this one
/// out: on Windows, a sharing violation (32), a lock violation (33), or a file being deleted (303), which the standard
/// library doesn't sort into a kind. Never on Linux or macOS.
fn in_use(e: &io::Error) -> bool {
    cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33 | 303))
}

/// Whether opening the lease's file may have been refused only because it, or its folder, is being deleted: on Windows,
/// "access denied" (5), which is also what a real lack of permission gives (spec 013, research R2).
fn being_deleted(e: &io::Error) -> bool {
    cfg!(windows) && e.kind() == io::ErrorKind::PermissionDenied
}

/// Why the lease's file couldn't be opened. A folder that is gone is `NotFound` (row L36), whatever the system said:
/// macOS reports `EINVAL` when the folder is removed while the file is being created in it (spec 013, row L43).
/// `folder` is the library's folder as [`LibraryPaths::folder`] gives it, `.` for a bare file name.
fn open_error(e: &io::Error, folder: &Path) -> io::ErrorKind {
    match std::fs::symlink_metadata(folder) {
        Err(m) if m.kind() == io::ErrorKind::NotFound => io::ErrorKind::NotFound,
        _ => e.kind(),
    }
}

/// Whether `file` is still the file at `path`.
#[cfg(unix)]
pub(crate) fn still_at(file: &File, path: &Path) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    let held = file.metadata()?;
    match std::fs::metadata(path) {
        Ok(found) => Ok(held.dev() == found.dev() && held.ino() == found.ino()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// On Windows the file can't be removed or renamed while it is open, so it is always the one at the path.
#[cfg(not(unix))]
pub(crate) fn still_at(_file: &File, _path: &Path) -> io::Result<bool> {
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::fs;

    thread_local! {
        static BETWEEN: RefCell<Option<Box<dyn FnOnce()>>> = RefCell::new(None);
    }

    /// Runs, once, what a test asked to run between opening the lease's file and locking it.
    pub(super) fn between_open_and_lock() {
        if let Some(then) = BETWEEN.with(|b| b.borrow_mut().take()) {
            then();
        }
    }

    /// The wait for a take that must succeed, where a zero wait could see a hold that is about to end: work a test runs
    /// between opening and locking, folder syncs included, on a loaded machine; or a lease just dropped whose file
    /// another test's new child process still has open for a moment, as every open file is until it starts its program.
    /// A wrong result still fails the test, only later (#77).
    const OUTLASTS_THE_WORK: Duration = Duration::from_secs(10);

    fn folder() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "kafkade-store-lease-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir(&dir).unwrap();
        dir
    }

    /// Spec 013, research R6: a lease knows the database path it was taken for and whether it is exclusive, for
    /// `remove`.
    #[test]
    fn a_lease_knows_its_path_and_mode() {
        let dir = folder();
        let db = dir.join("library.db");
        let exclusive = Lease::exclusive(&db, Duration::ZERO).unwrap();
        assert!(exclusive.is_exclusive());
        assert_eq!(exclusive.database(), db.as_path());
        drop(exclusive);
        let shared = Lease::shared(&db, OUTLASTS_THE_WORK).unwrap();
        assert!(!shared.is_exclusive());
        assert_eq!(shared.database(), db.as_path());
        assert_eq!(format!("{shared:?}"), "Lease");
        drop(shared);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Spec 013, research R2 and row L43: a take that opened the lease's file before a removal took it, and locks it
    /// after, lets go of the removed file and tries again: it holds the file now at the path, or, once the folder is
    /// gone too, is refused. Never the removed file.
    #[cfg(unix)]
    #[test]
    fn a_lease_locked_on_a_removed_file_is_taken_again() {
        use crate::{FolderChoice, remove};
        for folder_choice in [FolderChoice::Keep, FolderChoice::RemoveIfEmpty] {
            let dir = folder();
            let db = dir.join("library.db");
            let lease_path = dir.join("library.db.lease");
            let remover_db = db.clone();
            BETWEEN.with(|b| {
                *b.borrow_mut() = Some(Box::new(move || {
                    let remover = Lease::exclusive(&remover_db, Duration::ZERO).unwrap();
                    remove(remover, folder_choice).unwrap();
                }))
            });
            let taken = Lease::exclusive(&db, OUTLASTS_THE_WORK);
            match folder_choice {
                FolderChoice::Keep => {
                    let lease = taken.unwrap();
                    assert!(lease.is_at(&lease_path).unwrap(), "holding a removed file");
                }
                FolderChoice::RemoveIfEmpty => {
                    assert_eq!(taken.err(), Some(LeaseError::File(io::ErrorKind::NotFound)));
                    assert!(!dir.exists());
                }
            }
            let _ = fs::remove_dir_all(&dir);
        }
    }

    /// Spec 013: only a folder that is really gone turns an open failure into `NotFound`; a bare file name's folder is
    /// the current one, which is there.
    #[test]
    fn an_open_failure_is_not_found_only_when_the_folder_is_gone() {
        let denied = io::Error::from(io::ErrorKind::PermissionDenied);
        assert_eq!(
            open_error(&denied, Path::new(".")),
            io::ErrorKind::PermissionDenied
        );
        let paths = LibraryPaths::new(Path::new("library.db")).unwrap();
        assert_eq!(
            open_error(&denied, paths.folder()),
            io::ErrorKind::PermissionDenied
        );
        let dir = folder();
        let gone = dir.join("gone");
        assert_eq!(open_error(&denied, &gone), io::ErrorKind::NotFound);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Research R5: a lease file replaced between opening and locking is never the one held.
    #[cfg(unix)]
    #[test]
    fn a_file_replaced_before_it_is_locked_isnt_the_one_held() {
        use std::os::unix::fs::MetadataExt;
        let dir = folder();
        let db = dir.join("library.db");
        let lease_path = dir.join("library.db.lease");
        let replace = lease_path.clone();
        BETWEEN.with(|b| {
            *b.borrow_mut() = Some(Box::new(move || {
                let other = replace.with_extension("lease.new");
                fs::write(&other, b"").unwrap();
                fs::rename(&other, &replace).unwrap();
            }))
        });
        let lease = Lease::exclusive(&db, OUTLASTS_THE_WORK).unwrap();
        let at_path = fs::metadata(&lease_path).unwrap();
        let held = lease._file.metadata().unwrap();
        assert_eq!((held.dev(), held.ino()), (at_path.dev(), at_path.ino()));
        drop(lease);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Spec 013, research R2: on Windows, while another handle has the lease's file open without sharing, as the
    /// system does while removing it, taking the lease waits and is busy; it isn't refused with an uncategorized error.
    #[cfg(windows)]
    #[test]
    fn a_lease_file_another_handle_shuts_out_is_busy_after_the_wait() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = folder();
        let db = dir.join("library.db");
        let other = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(dir.join("library.db.lease"))
            .unwrap();
        let started = Instant::now();
        let taken = Lease::exclusive(&db, Duration::from_millis(200));
        assert_eq!(taken.err(), Some(LeaseError::Busy));
        assert!(started.elapsed() >= Duration::from_millis(200));
        drop(other);
        Lease::exclusive(&db, Duration::ZERO).unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Spec 013, research R2: on Windows, taking the lease while its folder is being deleted, which refuses opening as
    /// "access denied" until the deletion ends, waits, and is then refused because the folder is gone. If the system
    /// removes the folder's name at once instead, the take is refused at once, the same way.
    #[cfg(windows)]
    #[test]
    fn a_lease_taken_while_its_folder_is_deleted_is_refused_as_gone() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = folder();
        let db = dir.join("library.db");
        // FILE_FLAG_BACKUP_SEMANTICS, to open a folder. The default share mode lets it be deleted while open, and then
        // its deletion waits until this handle is closed.
        let holder = OpenOptions::new()
            .read(true)
            .custom_flags(0x0200_0000)
            .open(&dir)
            .unwrap();
        fs::remove_dir(&dir).unwrap();
        let closer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            drop(holder);
        });
        let taken = Lease::exclusive(&db, Duration::from_secs(5));
        closer.join().unwrap();
        assert_eq!(taken.err(), Some(LeaseError::File(io::ErrorKind::NotFound)));
        assert!(!dir.exists());
    }

    /// Research R5: on Windows the lease's file can't be removed while it is held.
    #[cfg(windows)]
    #[test]
    fn the_file_cant_be_removed_while_held() {
        let dir = folder();
        let db = dir.join("library.db");
        let lease = Lease::exclusive(&db, Duration::ZERO).unwrap();
        assert!(fs::remove_file(dir.join("library.db.lease")).is_err());
        drop(lease);
        fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(not(test))]
mod tests {
    pub(super) fn between_open_and_lock() {}
}

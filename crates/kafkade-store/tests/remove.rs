//! Removing a library (spec 013, rows L39 to L45). The rows that need a real encrypted library run in the SQLCipher
//! build; the rest run in both.

mod common;
use common::*;
use kafkade_store::{
    FolderChoice, FolderOutcome, Lease, LeaseFile, RemoveError, RemovedName, remove,
};
use std::fs;
use std::path::Path;
use std::time::Duration;

/// Made-up leftovers: a database being created, its journal, and a key check being written.
const LEFTOVERS: [&str; 3] = [
    "library.db.creating-0123456789abcdef",
    "library.db.creating-0123456789abcdef-journal",
    "library.db.kchk.tmp-fedcba9876543210",
];

/// Names that are the app's, or look like the store's without being them.
const OTHERS: [&str; 6] = [
    "library.db.khdr",
    "library.db.bak",
    "library.db.creating-0123",
    "library.db.kchk.tmp-ABCDEF0123456789",
    "library.db-journal.old",
    "notes.txt",
];

fn exclusive(db: &Path) -> Lease {
    Lease::exclusive(db, Duration::ZERO).expect("take the lease exclusively")
}

fn write_others(dir: &Path) {
    for name in OTHERS {
        fs::write(dir.join(name), format!("made-up {name}")).expect("write an app file");
    }
}

fn write_leftovers(dir: &Path) {
    for name in LEFTOVERS {
        fs::write(dir.join(name), b"made-up leftover").expect("write a leftover");
    }
}

/// Every name in `dir` that isn't the store's, with its kind, size and hash, to compare before and after.
#[cfg(feature = "sqlcipher-tests")]
fn others(dir: &Path) -> Vec<String> {
    let snap = snapshot(dir);
    OTHERS
        .iter()
        .map(|n| format!("{n}: {:?}", snap.entry(n)))
        .collect()
}

/// The names in `dir` that are the store's: library files, leftovers and the lease's file.
fn store_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = snapshot(dir)
        .names()
        .into_iter()
        .filter(|n| !OTHERS.contains(n))
        .map(str::to_owned)
        .collect();
    names.sort();
    names
}

/// L39: every store name goes, the lease's file last, and every other name stays as it was.
#[cfg(feature = "sqlcipher-tests")]
#[test]
fn l39_removing_takes_every_store_name_and_leaves_the_rest() {
    for journal in [Journal::Rollback, Journal::WriteAhead] {
        let dir = TempDir::new();
        let db = dir.db();
        library_with_check(&db, &key(1), &app(), journal);
        for suffix in ["-wal", "-shm", "-journal"] {
            fs::write(beside(&db, suffix), b"made-up journal bytes").expect("write a journal file");
        }
        write_leftovers(dir.path());
        write_others(dir.path());
        let lease = exclusive(&db);
        let others_before = others(dir.path());

        let removed = remove(lease, FolderChoice::Keep).expect("remove");

        assert!(removed.library, "{journal:?}");
        assert_eq!(removed.lease_file, LeaseFile::Removed, "{journal:?}");
        assert_eq!(removed.folder, FolderOutcome::NotAsked, "{journal:?}");
        assert!(
            store_names(dir.path()).is_empty(),
            "{journal:?}: {:?}",
            store_names(dir.path())
        );
        assert_eq!(others(dir.path()), others_before, "{journal:?}");
    }
}

/// L40: with none of the library's files there, removing reports no library, and removes the leftovers and the
/// lease's file.
#[test]
fn l40_removing_where_there_is_no_library_reports_none() {
    for with_leftovers in [true, false] {
        let dir = TempDir::new();
        let db = dir.db();
        if with_leftovers {
            write_leftovers(dir.path());
        }
        write_others(dir.path());
        let lease = exclusive(&db);

        let removed = remove(lease, FolderChoice::Keep).expect("remove");

        assert!(!removed.library, "with leftovers: {with_leftovers}");
        assert_eq!(removed.lease_file, LeaseFile::Removed);
        assert_eq!(removed.folder, FolderOutcome::NotAsked);
        assert!(
            store_names(dir.path()).is_empty(),
            "{:?}",
            store_names(dir.path())
        );
        assert_eq!(
            snapshot(dir.path()).names().len(),
            OTHERS.len(),
            "{:?}",
            snapshot(dir.path()).names()
        );
    }
}

/// L42: a lease held shared is refused before anything changes.
#[test]
fn l42_a_shared_lease_is_refused_before_anything_changes() {
    let dir = TempDir::new();
    let db = dir.db();
    fs::write(&db, b"made-up database bytes").expect("write a database file");
    write_leftovers(dir.path());
    write_others(dir.path());
    let lease = Lease::shared(&db, Duration::ZERO).expect("take the lease shared");
    let before = snapshot(dir.path());

    let result = remove(lease, FolderChoice::RemoveIfEmpty);

    assert_eq!(result.err(), Some(RemoveError::NotExclusive));
    assert_eq!(snapshot(dir.path()), before);
}

/// Removing what is already gone reports no library, and changes nothing but the lease's file it took again.
#[test]
fn removing_twice_reports_no_library_the_second_time() {
    let dir = TempDir::new();
    let db = dir.db();
    fs::write(&db, b"made-up database bytes").expect("write a database file");
    write_others(dir.path());

    let first = remove(exclusive(&db), FolderChoice::Keep).expect("remove");
    let second = remove(exclusive(&db), FolderChoice::Keep).expect("remove again");

    assert!(first.library);
    assert!(!second.library);
    assert_eq!(second.lease_file, LeaseFile::Removed);
    assert!(store_names(dir.path()).is_empty());
}

/// L41: a removal stopped after the database went is finished by removing again.
#[cfg(feature = "sqlcipher-tests")]
#[test]
fn l41_removing_again_after_a_stop_finishes() {
    let dir = TempDir::new();
    let db = dir.db();
    library_with_check(&db, &key(1), &app(), Journal::Rollback);
    write_leftovers(dir.path());
    fs::remove_file(&db).expect("remove the database, as a stop after the first step would");

    let removed = remove(exclusive(&db), FolderChoice::Keep).expect("remove again");

    assert!(removed.library, "the key check was still there");
    assert!(
        store_names(dir.path()).is_empty(),
        "{:?}",
        store_names(dir.path())
    );
}

/// L45: a folder with a store name stops the removal there: the names before it are gone, and it and every name
/// after it are left as they were.
#[test]
fn l45_a_folder_among_the_store_names_stops_the_removal() {
    let dir = TempDir::new();
    let db = dir.db();
    fs::write(&db, b"made-up database bytes").expect("write a database file");
    fs::create_dir(beside(&db, "-journal")).expect("make a folder with the journal's name");
    fs::write(beside(&db, ".kchk"), b"made-up key check").expect("write a key check");
    write_leftovers(dir.path());

    let result = remove(exclusive(&db), FolderChoice::RemoveIfEmpty);

    assert_eq!(
        result.err(),
        Some(RemoveError::Stopped {
            at: RemovedName::Journal,
            cause: std::io::ErrorKind::IsADirectory,
        })
    );
    let left = snapshot(dir.path());
    assert!(left.entry("library.db").is_none());
    assert_eq!(left.entry("library.db-journal"), Some(&Entry::Folder));
    assert!(left.entry("library.db.kchk").is_some());
    for name in LEFTOVERS {
        assert!(left.entry(name).is_some(), "{name}");
    }
}

/// L45 and FR-009: a store name that is a link is removed as a link; what it points to is left as it was.
#[cfg(unix)]
#[test]
fn l45_a_link_is_removed_as_a_link() {
    let dir = TempDir::new();
    let elsewhere = TempDir::new();
    let db = dir.db();
    let target = elsewhere.path().join("made-up.txt");
    fs::write(&target, b"made-up file outside the library's folder").expect("write the target");
    std::os::unix::fs::symlink(&target, beside(&db, ".kchk")).expect("link the key check's name");
    let before = snapshot(elsewhere.path());

    let removed = remove(exclusive(&db), FolderChoice::Keep).expect("remove");

    assert!(removed.library);
    assert!(store_names(dir.path()).is_empty());
    assert_eq!(snapshot(elsewhere.path()), before);
}

/// Runs only as a child started by the L43 tests. With the role `waiting`, says it is ready, then waits for the lease
/// on the folder's `library.db` while the parent removes the library, and checks what it got: busy, refused because
/// the folder is gone, or the lease on the file at the path with no library there. With the role `shared`, holds the
/// lease shared until the parent is done.
#[test]
fn child_during_a_removal() {
    let Some((role, folder)) = kafkade_testkit::child::role() else {
        return;
    };
    let db = folder.join("library.db");
    match role.as_str() {
        "waiting" => {
            kafkade_testkit::child::ready();
            match Lease::exclusive(&db, Duration::from_secs(20)) {
                Ok(lease) => {
                    let present = kafkade_store::present(&db).expect("see what is there");
                    assert!(
                        !present.any_library_file(),
                        "a library file after the removal"
                    );
                    assert!(
                        lease_file(&db).exists(),
                        "holding a lease on a removed file"
                    );
                    drop(lease);
                }
                Err(kafkade_store::LeaseError::Busy) => {}
                Err(kafkade_store::LeaseError::File(std::io::ErrorKind::NotFound)) => {}
                Err(other) => panic!("unexpected: {other:?}"),
            }
        }
        "shared" => {
            let lease = Lease::shared(&db, Duration::ZERO).expect("take the lease shared");
            kafkade_testkit::child::ready();
            kafkade_testkit::child::wait_until_done();
            drop(lease);
            return;
        }
        other => panic!("unknown role: {other}"),
    }
    kafkade_testkit::child::wait_until_done();
}

fn lease_file(db: &Path) -> std::path::PathBuf {
    kafkade_store::LibraryPaths::new(db)
        .expect("a file name")
        .lease()
        .to_path_buf()
}

/// L43 and SC-003: a process waiting for the lease while the library is removed never holds a lease on a removed file;
/// it ends busy, refused because the folder is gone, or holding the lease on the file at the path, with no library
/// there. 100 runs, half of them removing the folder too.
#[test]
fn l43_a_process_waiting_for_the_lease_never_holds_a_removed_file() {
    for run in 0..100 {
        let dir = TempDir::new();
        let db = dir.db();
        fs::write(&db, b"made-up database bytes").expect("write a database file");
        fs::write(beside(&db, ".kchk"), b"made-up key check").expect("write a key check");
        let lease = exclusive(&db);
        let child =
            kafkade_testkit::child::Child::start("child_during_a_removal", "waiting", dir.path());
        let folder = if run % 2 == 0 {
            FolderChoice::Keep
        } else {
            FolderChoice::RemoveIfEmpty
        };

        let removed = remove(lease, folder).expect("remove");

        assert!(removed.library, "run {run}");
        drop(child);
    }
}

/// L43: while another process holds the lease shared, the exclusive lease removal needs can't be taken, so the removal
/// never starts and nothing changes.
#[test]
fn l43_a_process_holding_the_lease_shared_stops_the_removal_before_it_starts() {
    let dir = TempDir::new();
    let db = dir.db();
    fs::write(&db, b"made-up database bytes").expect("write a database file");
    write_others(dir.path());
    let child =
        kafkade_testkit::child::Child::start("child_during_a_removal", "shared", dir.path());
    let before = snapshot(dir.path());

    let taken = Lease::exclusive(&db, Duration::from_millis(200));

    assert_eq!(taken.err(), Some(kafkade_store::LeaseError::Busy));
    assert_eq!(snapshot(dir.path()), before);
    drop(child);
}

/// D1 and FR-007: asked to, removing takes the folder too when nothing but the store's names was in it.
#[test]
fn the_folder_goes_when_only_store_names_were_in_it() {
    let parent = TempDir::new();
    let folder = parent.path().join("library");
    fs::create_dir(&folder).expect("make the library's folder");
    let db = folder.join("library.db");
    fs::write(&db, b"made-up database bytes").expect("write a database file");
    write_leftovers(&folder);

    let removed = remove(exclusive(&db), FolderChoice::RemoveIfEmpty).expect("remove");

    assert_eq!(removed.folder, FolderOutcome::Removed);
    assert!(!folder.exists());
}

/// L44: asked to remove the folder, removing keeps it, and what is in it, when anything but the store's names is
/// there.
#[test]
fn l44_a_folder_with_anything_else_in_it_is_kept() {
    for other in ["library.db.khdr", "library.db.bak", "a-subfolder"] {
        let dir = TempDir::new();
        let db = dir.db();
        fs::write(&db, b"made-up database bytes").expect("write a database file");
        if other == "a-subfolder" {
            fs::create_dir(dir.path().join(other)).expect("make a subfolder");
        } else {
            fs::write(dir.path().join(other), b"made-up app file").expect("write an app file");
        }

        let removed = remove(exclusive(&db), FolderChoice::RemoveIfEmpty).expect("remove");

        assert_eq!(
            removed.folder,
            FolderOutcome::Kept(std::io::ErrorKind::DirectoryNotEmpty),
            "{other}"
        );
        assert_eq!(snapshot(dir.path()).names(), [other], "{other}");
    }
}

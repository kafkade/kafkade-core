//! Sorting a library's folder (spec 012, row L37). Names only: runs in both builds.

mod common;
use common::*;
use kafkade_store::{FolderContents, Leftover, LibraryPaths, NameKind};
use std::ffi::{OsStr, OsString};
use std::fs;

const SUFFIX: &str = "0123456789abcdef";

/// Every kind of name, and what it must be sorted as.
fn names() -> Vec<(String, NameKind)> {
    let leftover = |kind| NameKind::Leftover(kind);
    vec![
        ("library.db".into(), NameKind::LibraryFile),
        ("library.db-journal".into(), NameKind::LibraryFile),
        ("library.db-wal".into(), NameKind::LibraryFile),
        ("library.db-shm".into(), NameKind::LibraryFile),
        ("library.db.kchk".into(), NameKind::LibraryFile),
        (
            format!("library.db.creating-{SUFFIX}"),
            leftover(Leftover::Creating),
        ),
        (
            format!("library.db.creating-{SUFFIX}-journal"),
            leftover(Leftover::CreatingJournal),
        ),
        (
            format!("library.db.kchk.tmp-{SUFFIX}"),
            leftover(Leftover::WritingKeyCheck),
        ),
        ("library.db.lease".into(), NameKind::Lease),
        // The app's own files.
        ("library.db.khdr".into(), NameKind::Other),
        ("notes.txt".into(), NameKind::Other),
        // Look-alikes.
        // Not hexadecimal. An uppercase look-alike would be the real leftover on a disk that ignores case.
        (
            "library.db.creating-0123456789abcdeg".into(),
            NameKind::Other,
        ),
        ("library.db.creating-0123".into(), NameKind::Other),
        ("library.db.leasex".into(), NameKind::Other),
        ("library.dbx".into(), NameKind::Other),
        ("library.db.kchk.tmp-".into(), NameKind::Other),
        ("other.db-wal".into(), NameKind::Other),
    ]
}

#[test]
fn l37_each_name_is_sorted_exactly_once_and_only_exact_names_are_the_store_s() {
    let dir = TempDir::new();
    let paths = LibraryPaths::new(&dir.db()).unwrap();
    let mut expected = FolderContents::default();
    for (name, kind) in names() {
        fs::write(dir.path().join(&name), b"made-up").unwrap();
        assert_eq!(paths.kind(OsStr::new(&name)), kind, "{name}");
        let name = OsString::from(name);
        match kind {
            NameKind::LibraryFile => expected.library_files.push(name),
            NameKind::Leftover(leftover) => expected.leftovers.push((name, leftover)),
            NameKind::Lease => expected.lease = true,
            NameKind::Other => expected.other.push(name),
            _ => unreachable!(),
        }
    }
    // A folder beside the library is another name too.
    fs::create_dir(dir.path().join("attachments")).unwrap();
    expected.other.push(OsString::from("attachments"));

    let mut sorted = kafkade_store::folder(&dir.db()).unwrap();
    for list in [
        &mut sorted.library_files,
        &mut sorted.other,
        &mut expected.library_files,
        &mut expected.other,
    ] {
        list.sort();
    }
    sorted.leftovers.sort_by(|a, b| a.0.cmp(&b.0));
    expected.leftovers.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(sorted, expected);
    let total = sorted.library_files.len()
        + sorted.leftovers.len()
        + usize::from(sorted.lease)
        + sorted.other.len();
    assert_eq!(total, names().len() + 1, "every name once");
}

#[test]
fn a_missing_folder_is_not_found() {
    let dir = TempDir::new();
    let db = dir.path().join("missing").join("library.db");
    assert_eq!(
        kafkade_store::folder(&db).unwrap_err(),
        kafkade_store::OpenError::File(std::io::ErrorKind::NotFound)
    );
}

/// macOS refuses names that aren't valid UTF-8, so this runs on Linux only.
#[cfg(target_os = "linux")]
#[test]
fn a_name_that_isnt_text_is_another_name() {
    use std::os::unix::ffi::OsStrExt;
    let dir = TempDir::new();
    let name = OsStr::from_bytes(b"library.db.\xff");
    fs::write(dir.path().join(name), b"made-up").unwrap();
    let paths = LibraryPaths::new(&dir.db()).unwrap();
    assert_eq!(paths.kind(name), NameKind::Other);
    assert_eq!(
        kafkade_store::folder(&dir.db()).unwrap().other,
        vec![name.to_os_string()]
    );
}

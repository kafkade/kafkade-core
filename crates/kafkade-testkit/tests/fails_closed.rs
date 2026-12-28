//! User Story 2 (spec 008): a scan can't pass by mistake (FR-008 to FR-011, SC-003). All data is made up.

use kafkade_testkit::scan::{Reason, Report, Scan, ScanError, ScanFailure};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

const MARKER: &str = "KTKMARK7Q2X9ZZ";

struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "kafkade-testkit-closed-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for entry in walk(&self.0) {
                let _ = fs::set_permissions(&entry, fs::Permissions::from_mode(0o755));
            }
        }
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(unix)]
fn walk(dir: &std::path::Path) -> Vec<PathBuf> {
    let mut out = vec![dir.to_path_buf()];
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                out.extend(walk(&e.path()));
            } else {
                out.push(e.path());
            }
        }
    }
    out
}

fn marker_scan() -> Scan {
    Scan::new().marker(MARKER)
}

fn failures(report: &Report) -> &[ScanFailure] {
    report.failures()
}

#[cfg(unix)]
fn running_as_root() -> bool {
    std::process::Command::new("id")
        .arg("-u")
        .output()
        .is_ok_and(|o| o.stdout.trim_ascii() == b"0")
}

#[test]
fn weak_markers_and_short_secrets_are_refused() {
    let folder = Folder::new();
    let run = |scan: Scan| scan.root(&folder.0).run().unwrap_err();
    assert_eq!(
        run(Scan::new().marker("SHORT12345")),
        ScanError::WeakMarker(1)
    );
    assert_eq!(
        run(Scan::new().marker(MARKER).marker("KTK-MARK-7Q2X9")),
        ScanError::WeakMarker(2)
    );
    assert_eq!(run(Scan::new().secret(&[7; 15])), ScanError::ShortSecret(1));
    assert_eq!(run(Scan::new()), ScanError::NothingToFind);
    assert_eq!(marker_scan().run().unwrap_err(), ScanError::NoRoots);
}

#[test]
fn a_missing_root_or_a_file_fails() {
    let folder = Folder::new();
    let file = folder.0.join("a.txt");
    fs::write(&file, b"made-up").unwrap();
    let report = marker_scan()
        .root(folder.0.join("missing"))
        .root(&file)
        .run()
        .unwrap();
    assert_eq!(
        failures(&report),
        [
            ScanFailure::RootMissing { root: 1 },
            ScanFailure::RootMissing { root: 2 }
        ]
    );
    assert!(!report.passed());
}

#[test]
fn an_empty_root_fails_unless_allowed() {
    let folder = Folder::new();
    fs::create_dir(folder.0.join("empty-subfolder")).unwrap();
    let refused = marker_scan().root(&folder.0).run().unwrap();
    assert_eq!(failures(&refused), [ScanFailure::RootEmpty { root: 1 }]);
    let allowed = marker_scan().root_may_be_empty(&folder.0).run().unwrap();
    assert!(allowed.passed(), "{allowed}");
}

#[test]
fn a_root_whose_only_file_is_excluded_is_empty() {
    let folder = Folder::new();
    let export = folder.0.join("export.csv");
    fs::write(&export, format!("{MARKER},made-up")).unwrap();
    let report = marker_scan()
        .root(&folder.0)
        .exclude(&export, Reason::Export)
        .run()
        .unwrap();
    assert_eq!(failures(&report), [ScanFailure::RootEmpty { root: 1 }]);
    assert!(report.findings().is_empty());
}

#[test]
fn an_exclusion_is_listed_with_its_reason_code_and_matches_only_itself() {
    let folder = Folder::new();
    fs::write(folder.0.join("a.txt"), b"made-up").unwrap();
    let export = folder.0.join("export-*.csv");
    fs::write(&export, format!("{MARKER},made-up")).unwrap();
    // A file whose name the excluded one would match, were the path a pattern.
    fs::write(folder.0.join("export-1.csv"), format!("{MARKER},made-up")).unwrap();
    let report = marker_scan()
        .root(&folder.0)
        .exclude(&export, Reason::Export)
        .run()
        .unwrap();
    assert_eq!(
        report.exclusions(),
        [(1, "export-*.csv".to_owned(), Reason::Export)]
    );
    let found: Vec<&str> = report.findings().iter().map(|f| f.path.as_str()).collect();
    assert_eq!(found, ["export-1.csv"]);
    assert!(
        report
            .to_string()
            .contains("excluded: root 1, export-*.csv (export)")
    );
}

#[test]
fn bad_exclusions_are_refused() {
    let folder = Folder::new();
    fs::create_dir(folder.0.join("sub")).unwrap();
    fs::write(folder.0.join("sub/a.txt"), b"made-up").unwrap();
    let elsewhere = Folder::new();
    fs::write(elsewhere.0.join("b.txt"), b"made-up").unwrap();
    for path in [
        elsewhere.0.join("b.txt"),
        folder.0.join("sub"),
        folder.0.join("missing.txt"),
    ] {
        let error = marker_scan()
            .root(&folder.0)
            .exclude(&path, Reason::Fixture)
            .run()
            .unwrap_err();
        assert_eq!(error, ScanError::BadExclusion(1));
    }
}

#[cfg(unix)]
#[test]
fn links_are_never_followed_and_a_linked_root_is_refused() {
    use std::os::unix::fs::symlink;
    let folder = Folder::new();
    let outside = Folder::new();
    fs::write(outside.0.join("secret.txt"), format!("{MARKER} made-up")).unwrap();
    fs::write(folder.0.join("a.txt"), b"made-up").unwrap();
    symlink(&outside.0, folder.0.join("to-outside")).unwrap();
    let report = marker_scan().root(&folder.0).run().unwrap();
    assert!(report.passed(), "{report}");
    assert_eq!(report.links(), [(1, "to-outside".to_owned())]);

    let linked_root = folder.0.join("linked-root");
    symlink(&outside.0, &linked_root).unwrap();
    let report = marker_scan().root(&linked_root).run().unwrap();
    assert_eq!(failures(&report), [ScanFailure::RootIsLink { root: 1 }]);
}

#[cfg(unix)]
#[test]
fn a_root_through_a_linked_parent_is_scanned_at_its_real_path() {
    use std::os::unix::fs::symlink;
    let real = Folder::new();
    fs::create_dir(real.0.join("library")).unwrap();
    fs::write(real.0.join("library/a.txt"), format!("{MARKER} made-up")).unwrap();
    let links = Folder::new();
    symlink(&real.0, links.0.join("parent")).unwrap();
    let through = links.0.join("parent").join("library");
    let report = marker_scan().root(&through).run().unwrap();
    let found: Vec<&str> = report.findings().iter().map(|f| f.path.as_str()).collect();
    assert_eq!(found, ["a.txt"], "{report}");
    // Exclusions given through the same linked parent still resolve.
    let report = marker_scan()
        .root(&through)
        .exclude(through.join("a.txt"), Reason::Fixture)
        .root_may_be_empty(&real.0)
        .run();
    assert!(report.is_ok(), "{report:?}");
}

#[cfg(unix)]
#[test]
fn excluding_a_link_never_hides_its_target() {
    use std::os::unix::fs::symlink;
    let folder = Folder::new();
    fs::write(folder.0.join("target.txt"), format!("{MARKER} made-up")).unwrap();
    symlink(folder.0.join("target.txt"), folder.0.join("alias.txt")).unwrap();
    fs::create_dir(folder.0.join("real")).unwrap();
    fs::write(folder.0.join("real/inner.txt"), format!("{MARKER} made-up")).unwrap();
    symlink(folder.0.join("real"), folder.0.join("linked")).unwrap();
    for excluded in [
        folder.0.join("alias.txt"),
        folder.0.join("linked/inner.txt"),
    ] {
        let error = marker_scan()
            .root(&folder.0)
            .exclude(&excluded, Reason::Fixture)
            .run()
            .unwrap_err();
        assert_eq!(error, ScanError::BadExclusion(1));
    }
    let report = marker_scan().root(&folder.0).run().unwrap();
    let found: Vec<&str> = report.findings().iter().map(|f| f.path.as_str()).collect();
    assert_eq!(found, ["real/inner.txt", "target.txt"]);
}

#[cfg(unix)]
#[test]
fn unreadable_files_and_folders_fail() {
    use std::os::unix::fs::PermissionsExt;
    if running_as_root() {
        return;
    }
    let folder = Folder::new();
    fs::write(folder.0.join("a.txt"), b"made-up").unwrap();
    let locked = folder.0.join("locked.txt");
    fs::write(&locked, b"made-up").unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let closed = folder.0.join("closed");
    fs::create_dir(&closed).unwrap();
    fs::write(closed.join("inside.txt"), b"made-up").unwrap();
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
    let report = marker_scan().root(&folder.0).run().unwrap();
    assert_eq!(
        failures(&report),
        [
            ScanFailure::Unreadable {
                root: 1,
                path: "closed".into()
            },
            ScanFailure::Unreadable {
                root: 1,
                path: "locked.txt".into()
            },
        ]
    );
}

#[cfg(unix)]
#[test]
fn a_fifo_fails_unless_excluded() {
    let folder = Folder::new();
    fs::write(folder.0.join("a.txt"), b"made-up").unwrap();
    let fifo = folder.0.join("pipe");
    let made = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .unwrap();
    assert!(made.success());
    let report = marker_scan().root(&folder.0).run().unwrap();
    assert_eq!(
        failures(&report),
        [ScanFailure::NotRegular {
            root: 1,
            path: "pipe".into()
        }]
    );
    let report = marker_scan()
        .root(&folder.0)
        .exclude(&fifo, Reason::System)
        .run()
        .unwrap();
    assert!(report.passed(), "{report}");
}

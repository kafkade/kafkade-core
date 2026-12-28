//! `kafkade-scan` (spec 008, FR-014, contracts/cli.md). All data is made up.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

const MARKER: &str = "KTKMARK7Q2X9ZZ";

struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "kafkade-testkit-cli-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join("root")).unwrap();
        fs::write(path.join("markers.txt"), format!("# made-up\n\n{MARKER}\n")).unwrap();
        fs::write(
            path.join("secrets.txt"),
            format!("# made-up\n{}\n", "07".repeat(32)),
        )
        .unwrap();
        Folder(path)
    }

    fn root(&self) -> PathBuf {
        self.0.join("root")
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn scan(args: &[&std::ffi::OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kafkade-scan"))
        .args(args)
        .output()
        .unwrap()
}

fn os(p: &Path) -> &std::ffi::OsStr {
    p.as_os_str()
}

#[test]
fn a_clean_folder_exits_0_and_a_finding_exits_1() {
    let f = Folder::new();
    fs::write(f.root().join("a.txt"), b"made-up text").unwrap();
    let (markers, secrets, root) = (f.file("markers.txt"), f.file("secrets.txt"), f.root());
    let args = [
        "--markers".as_ref(),
        os(&markers),
        "--secrets".as_ref(),
        os(&secrets),
        os(&root),
    ];
    let clean = scan(&args);
    assert_eq!(clean.status.code(), Some(0), "{clean:?}");
    assert!(String::from_utf8_lossy(&clean.stdout).contains("Passed."));

    fs::write(f.root().join("b.txt"), [7u8; 32]).unwrap();
    let found = scan(&args);
    assert_eq!(found.status.code(), Some(1));
    let text = String::from_utf8_lossy(&found.stdout);
    assert!(
        text.contains("found: root 1, b.txt: secret 1 as raw"),
        "{text}"
    );
    assert!(!text.contains(MARKER));
}

#[test]
fn an_exclusion_is_listed_with_its_reason() {
    let f = Folder::new();
    fs::write(f.root().join("a.txt"), b"made-up text").unwrap();
    let export = f.root().join("export.csv");
    fs::write(&export, format!("{MARKER},made-up")).unwrap();
    let (markers, root) = (f.file("markers.txt"), f.root());
    let out = scan(&[
        "--markers".as_ref(),
        os(&markers),
        "--exclude".as_ref(),
        os(&export),
        "--reason".as_ref(),
        "export".as_ref(),
        os(&root),
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("excluded: root 1, export.csv (export)"),
        "{text}"
    );
}

#[test]
fn an_empty_root_passes_only_when_allowed() {
    let f = Folder::new();
    let (markers, root) = (f.file("markers.txt"), f.root());
    let refused = scan(&["--markers".as_ref(), os(&markers), os(&root)]);
    assert_eq!(refused.status.code(), Some(1));
    let allowed = scan(&[
        "--markers".as_ref(),
        os(&markers),
        "--allow-empty".as_ref(),
        os(&root),
        os(&root),
    ]);
    assert_eq!(allowed.status.code(), Some(0), "{allowed:?}");
    // A folder given twice is allowed to be empty both times.
    let twice = scan(&[
        "--markers".as_ref(),
        os(&markers),
        os(&root),
        "--allow-empty".as_ref(),
        os(&root),
        os(&root),
    ]);
    assert_eq!(twice.status.code(), Some(0), "{twice:?}");
}

#[test]
fn bad_input_exits_2() {
    let f = Folder::new();
    fs::write(f.root().join("a.txt"), b"made-up text").unwrap();
    let root = f.root();
    let weak = f.file("weak.txt");
    fs::write(&weak, "SHORT\n").unwrap();
    let short = f.file("short.txt");
    fs::write(&short, "0707\n").unwrap();
    let not_hex = f.file("not-hex.txt");
    fs::write(&not_hex, "zz".repeat(20)).unwrap();
    let markers = f.file("markers.txt");
    for args in [
        vec![os(&root)],
        vec!["--markers".as_ref(), os(&weak), os(&root)],
        vec!["--secrets".as_ref(), os(&short), os(&root)],
        vec!["--secrets".as_ref(), os(&not_hex), os(&root)],
        vec!["--markers".as_ref(), os(&markers)],
        vec![
            "--markers".as_ref(),
            os(&markers),
            "--what".as_ref(),
            os(&root),
        ],
        vec![
            "--markers".as_ref(),
            os(&markers),
            "--exclude".as_ref(),
            os(&root),
            "--reason".as_ref(),
            "because".as_ref(),
            os(&root),
        ],
    ] {
        let out = scan(&args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        let text = String::from_utf8_lossy(&out.stderr);
        assert!(!text.contains("SHORT") && !text.contains("0707"), "{text}");
    }
}

//! User Story 1 (spec 008): the scanner finds every marker and secret in every form and place, and nothing in a clean
//! folder (SC-001, FR-004, FR-006, FR-007, FR-012, FR-013). All data is made up.

use kafkade_testkit::scan::{Finding, Form, Pattern, Report, SEARCHED, Scan};
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

const MARKER: &str = "KTKMARK7Q2X9ZZ";
const SECRET: &[u8; 32] = b"made-up key, never a real one 01";

struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "kafkade-testkit-scan-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn scan(folder: &Folder) -> Report {
    Scan::new()
        .marker(MARKER)
        .secret(SECRET)
        .root(&folder.0)
        .run()
        .unwrap()
}

/// Made-up filler around a pattern, so it is never alone in the file.
fn wrapped(middle: &[u8]) -> Vec<u8> {
    let mut bytes = b"made-up text before; ".to_vec();
    bytes.extend_from_slice(middle);
    bytes.extend_from_slice(b"; made-up text after");
    bytes
}

fn utf16(text: &str, big_endian: bool) -> Vec<u8> {
    text.encode_utf16()
        .flat_map(|u| {
            if big_endian {
                u.to_be_bytes()
            } else {
                u.to_le_bytes()
            }
        })
        .collect()
}

fn base64(bytes: &[u8], url_safe: bool, pad: bool) -> String {
    let alphabet: &[u8; 64] = if url_safe {
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
    } else {
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
    };
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(alphabet[(n >> (18 - 6 * i) & 63) as usize]));
            } else if pad {
                out.push('=');
            }
        }
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn only(report: &Report, pattern: Pattern, form: Form) {
    let found: Vec<(Pattern, Form)> = report
        .findings()
        .iter()
        .map(|f| (f.pattern, f.form))
        .collect();
    assert_eq!(found, [(pattern, form)], "{report}");
}

#[test]
fn each_marker_form_gives_exactly_one_finding() {
    let lower = MARKER.to_ascii_lowercase();
    let cases: [(&str, Vec<u8>, Form); 4] = [
        ("utf8.txt", wrapped(lower.as_bytes()), Form::Utf8),
        ("le.txt", wrapped(&utf16(MARKER, false)), Form::Utf16Le),
        ("be.txt", wrapped(&utf16(&lower, true)), Form::Utf16Be),
        ("x.bin", Vec::new(), Form::Name),
    ];
    for (name, bytes, form) in cases {
        let folder = Folder::new();
        if form == Form::Name {
            folder.write(&format!("note-{MARKER}.txt"), b"made-up");
        } else {
            folder.write(name, &bytes);
        }
        only(&scan(&folder), Pattern::Marker(1), form);
    }
}

#[test]
fn each_secret_form_gives_exactly_one_finding() {
    let mut cases: Vec<(String, Vec<u8>, Form)> = vec![
        ("raw".into(), wrapped(SECRET), Form::Raw),
        ("hex".into(), wrapped(hex(SECRET).as_bytes()), Form::Hex),
        (
            "HEX".into(),
            wrapped(hex(SECRET).to_uppercase().as_bytes()),
            Form::Hex,
        ),
        (
            "debug".into(),
            wrapped(format!("{:?}", SECRET.to_vec()).as_bytes()),
            Form::Decimal,
        ),
        (
            "json".into(),
            wrapped(
                SECRET
                    .iter()
                    .map(u8::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
                    .as_bytes(),
            ),
            Form::Decimal,
        ),
    ];
    // Base64 inside a longer base64 text, at each offset, in both alphabets, padded and not.
    for url_safe in [false, true] {
        for pad in [false, true] {
            for before in 0..3 {
                let mut bytes = vec![0x5au8; before];
                bytes.extend_from_slice(SECRET);
                cases.push((
                    format!("b64-{url_safe}-{pad}-{before}"),
                    wrapped(base64(&bytes, url_safe, pad).as_bytes()),
                    Form::Base64,
                ));
            }
        }
    }
    for (name, bytes, form) in cases {
        let folder = Folder::new();
        folder.write(&format!("{name}.txt"), &bytes);
        let report = scan(&folder);
        only(&report, Pattern::Secret(1), form);
        assert!(!report.passed(), "{name}");
    }
}

#[test]
fn a_clean_folder_passes() {
    let folder = Folder::new();
    folder.write("a.txt", &wrapped(b"nothing to see"));
    fs::create_dir(folder.0.join("sub")).unwrap();
    folder.write("sub/b.bin", &[0u8; 4096]);
    let report = scan(&folder);
    assert!(report.passed(), "{report}");
    assert_eq!(report.roots()[0].files, 2);
    assert_eq!(
        report.roots()[0].bytes,
        4096 + wrapped(b"nothing to see").len() as u64
    );
}

#[test]
fn overlapping_and_nested_patterns_are_each_found() {
    let folder = Folder::new();
    // Two markers that overlap, and a secret whose hexadecimal form is followed at once by a marker.
    let first = "AAAAKTKMARK7Q2X9";
    let second = "KTKMARK7Q2X9ZZZZ";
    folder.write("overlap.txt", &wrapped(b"aaaaktkmark7q2x9zzzz"));
    let mut text = hex(SECRET);
    text.push_str(MARKER);
    folder.write("both.txt", &wrapped(text.as_bytes()));
    let report = Scan::new()
        .markers(&[first, second, MARKER])
        .secret(SECRET)
        .root(&folder.0)
        .run()
        .unwrap();
    let found: Vec<(String, Pattern)> = report
        .findings()
        .iter()
        .map(|f| (f.path.clone(), f.pattern))
        .collect();
    assert_eq!(
        found,
        [
            ("both.txt".into(), Pattern::Marker(3)),
            ("both.txt".into(), Pattern::Secret(1)),
            ("overlap.txt".into(), Pattern::Marker(1)),
            ("overlap.txt".into(), Pattern::Marker(2)),
            // The fixture also holds the third marker, inside the other two.
            ("overlap.txt".into(), Pattern::Marker(3)),
        ],
        "{report}"
    );
}

#[test]
fn a_pattern_across_two_pieces_is_found() {
    const PIECE: usize = 1 << 20;
    for (pattern, bytes) in [
        (Pattern::Marker(1), MARKER.as_bytes()),
        (Pattern::Secret(1), &SECRET[..]),
    ] {
        let folder = Folder::new();
        let mut file = vec![b'.'; PIECE - bytes.len() / 2];
        file.extend_from_slice(bytes);
        file.extend_from_slice(&[b'.'; 100]);
        folder.write("big.bin", &file);
        let report = scan(&folder);
        let found: Vec<Pattern> = report.findings().iter().map(|f| f.pattern).collect();
        assert_eq!(found, [pattern], "{report}");
    }
}

fn plain(db: &Path) -> Connection {
    let conn = Connection::open(db).unwrap();
    conn.execute_batch(&format!(
        "CREATE TABLE note (id INTEGER PRIMARY KEY, body TEXT NOT NULL);
         WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 40)
         INSERT INTO note (body) SELECT 'made-up note {MARKER} ' || i FROM n;"
    ))
    .unwrap();
    conn
}

fn files_with_marker(report: &Report) -> Vec<String> {
    let mut paths: Vec<String> = report
        .findings()
        .iter()
        .filter(|f| f.pattern == Pattern::Marker(1))
        .map(|f| f.path.clone())
        .collect();
    paths.dedup();
    paths
}

#[test]
fn an_unencrypted_library_and_its_log_are_found() {
    let folder = Folder::new();
    let db = folder.0.join("library.db");
    {
        let conn = Connection::open(&db).unwrap();
        let mode: String = conn
            .query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
    }
    let conn = plain(&db);
    conn.execute_batch("PRAGMA wal_autocheckpoint = 0;")
        .unwrap();
    conn.execute_batch(&format!(
        "INSERT INTO note (body) VALUES ('only in the log {MARKER}');"
    ))
    .unwrap();
    assert!(folder.0.join("library.db-wal").exists());
    let report = scan(&folder);
    assert!(
        files_with_marker(&report).contains(&"library.db-wal".to_owned()),
        "{report}"
    );
    drop(conn);
}

#[test]
fn an_unencrypted_library_and_its_hot_journal_are_found() {
    let work = Folder::new();
    let source = work.0.join("source.db");
    let conn = plain(&source);
    conn.execute_batch(
        "PRAGMA cache_size = 2; BEGIN;
         UPDATE note SET body = printf('%.400c', 'x');
         WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 500)
         INSERT INTO note (body) SELECT printf('%.400c', 'y') FROM n;",
    )
    .unwrap();
    // Copied in the middle of the transaction, as a crash would leave them: the journal holds the saved pages.
    let folder = Folder::new();
    fs::copy(&source, folder.0.join("library.db")).unwrap();
    fs::copy(
        work.0.join("source.db-journal"),
        folder.0.join("library.db-journal"),
    )
    .unwrap();
    conn.execute_batch("ROLLBACK;").unwrap();
    assert!(
        fs::metadata(folder.0.join("library.db-journal"))
            .unwrap()
            .len()
            > 0
    );
    let report = scan(&folder);
    assert!(
        files_with_marker(&report).contains(&"library.db-journal".to_owned()),
        "{report}"
    );
}

#[test]
fn the_report_lists_what_was_read_and_found() {
    let folder = Folder::new();
    folder.write("a.txt", &wrapped(MARKER.as_bytes()));
    let report = scan(&folder);
    let text = report.to_string();
    assert!(text.contains("root 1: "), "{text}");
    assert!(text.contains("(1 files, "), "{text}");
    assert!(
        text.contains("found: root 1, a.txt: marker 1 as utf-8"),
        "{text}"
    );
    assert!(text.contains("Failed: 1 findings, 0 failures."), "{text}");
    assert!(text.ends_with(SEARCHED), "{text}");
    assert_eq!(
        report.findings(),
        [Finding {
            root: 1,
            path: "a.txt".into(),
            pattern: Pattern::Marker(1),
            form: Form::Utf8
        }]
    );
}

#[test]
fn scanning_changes_nothing() {
    let folder = Folder::new();
    let a = folder.write("a.txt", &wrapped(MARKER.as_bytes()));
    let b = folder.write("b.bin", &[1u8; 5000]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&b, fs::Permissions::from_mode(0o640)).unwrap();
    }
    let look = |p: &Path| {
        let meta = fs::metadata(p).unwrap();
        (
            fs::read(p).unwrap(),
            meta.len(),
            meta.modified().unwrap(),
            meta.permissions(),
        )
    };
    let before = (look(&a), look(&b));
    let _ = scan(&folder);
    assert_eq!((look(&a), look(&b)), before);
}

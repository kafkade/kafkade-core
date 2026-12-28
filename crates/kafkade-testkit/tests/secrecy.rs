//! User Story 4 (spec 008): text never carries a secret, and nothing the crate makes holds a marker or a secret
//! (FR-003, FR-019, SC-004). All data is made up.

use kafkade_testkit::interrupt::{self, Interruption};
use kafkade_testkit::scan::{Form, Reason, Scan, ScanError, ScanFailure};
use kafkade_testkit::secrecy::{self, Leak};
use kafkade_testkit::this_test;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

const MARKER: &str = "KTKMARK7Q2X9ZZ";
const SECRET: &[u8; 32] = b"made-up key, never a real one 01";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[test]
fn every_written_form_of_a_secret_is_caught() {
    let forms = [
        (String::from_utf8(SECRET.to_vec()).unwrap(), Form::Raw),
        (hex(SECRET), Form::Hex),
        (hex(SECRET).to_uppercase(), Form::Hex),
        (base64(SECRET), Form::Base64),
        (base64(&[b"x", &SECRET[..]].concat()), Form::Base64),
        (format!("{:?}", SECRET.to_vec()), Form::Decimal),
    ];
    for (text, form) in forms {
        let wrapped = format!("an error: {text} and more");
        let leak = secrecy::check(
            &["clean", &wrapped],
            &[b"another made-up key, 32 bytes!!!", SECRET],
        )
        .unwrap_err();
        assert_eq!(
            leak,
            Leak {
                text: 2,
                secret: 2,
                form
            }
        );
        let shown = format!("{leak} {leak:?}");
        assert!(!shown.contains(&text), "{shown}");
    }
    assert_eq!(
        secrecy::check(&["the database doesn't open", ""], &[SECRET]),
        Ok(())
    );
}

#[test]
#[should_panic(expected = "every secret needs 16 or more bytes")]
fn a_short_secret_is_refused() {
    let _ = secrecy::check(&["text"], &[&[7u8; 8]]);
}

struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "kafkade-testkit-secrecy-{}-{}",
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
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Fails if any text holds the marker in any letter case, or the secret in any form.
fn assert_clean(texts: &[String]) {
    for text in texts {
        assert!(
            !text
                .to_ascii_lowercase()
                .contains(&MARKER.to_ascii_lowercase()),
            "{text}"
        );
    }
    let all: Vec<&str> = texts.iter().map(String::as_str).collect();
    assert_eq!(secrecy::check(&all, &[SECRET]), Ok(()));
}

#[test]
fn scan_reports_and_errors_hold_no_marker_or_secret() {
    let folder = Folder::new();
    let named = folder
        .0
        .join(format!("notes-{}", MARKER.to_ascii_lowercase()));
    fs::create_dir(&named).unwrap();
    fs::write(named.join("a.txt"), format!("made-up {MARKER}")).unwrap();
    fs::write(folder.0.join(format!("key-{}.bin", hex(SECRET))), SECRET).unwrap();
    let export = folder.0.join("export.csv");
    fs::write(&export, format!("{MARKER},made-up")).unwrap();
    let scan = Scan::new()
        .marker(MARKER)
        .secret(SECRET)
        .root(&folder.0)
        .root(folder.0.join(format!("missing-{MARKER}")))
        .exclude(&export, Reason::Export);
    let report = scan.run().unwrap();
    // Names are searched for markers only (contracts/scanner.md); a secret in a name is still hidden.
    assert_eq!(report.findings().len(), 3, "{report}");
    let mut texts = vec![
        report.to_string(),
        format!("{report:?}"),
        format!("{scan:?}"),
    ];
    for failure in report.failures() {
        texts.push(failure.to_string());
        texts.push(format!("{failure:?}"));
    }
    for error in [
        ScanError::WeakMarker(1),
        ScanError::ShortSecret(1),
        ScanError::BadExclusion(1),
        ScanError::NothingToFind,
        ScanError::NoRoots,
    ] {
        texts.push(error.to_string());
        texts.push(format!("{error:?}"));
    }
    let failure = ScanFailure::Changed {
        root: 1,
        path: "a".into(),
    };
    texts.push(failure.to_string());
    assert_clean(&texts);
}

#[test]
fn interruption_failures_hold_no_marker_or_secret() {
    let interruption = Interruption::new()
        .operation(|dir| {
            println!("{MARKER} {}", hex(SECRET));
            eprintln!("{MARKER} {}", hex(SECRET));
            fs::write(dir.join(format!("{MARKER}.tmp")), SECRET).unwrap();
            interrupt::point("with plaintext");
        })
        .check(|_, _| panic!("{MARKER} {}", hex(SECRET)))
        .marker(MARKER)
        .secret(SECRET);
    let shown = format!("{interruption:?}");
    let failure = interruption.try_run(&this_test!()).unwrap_err();
    failure.discard_folder();
    assert_clean(&[shown, failure.to_string(), format!("{failure:?}")]);
}

#[test]
fn a_failing_check_s_panic_stays_in_its_child() {
    let failure = Interruption::new()
        .operation(|dir| {
            fs::write(dir.join("a.txt"), b"made-up").unwrap();
            interrupt::point("written");
        })
        .check(|_, _| panic!("{MARKER} {}", hex(SECRET)))
        .marker(MARKER)
        .secret(SECRET)
        .try_run(&this_test!())
        .unwrap_err();
    failure.discard_folder();
    assert_clean(&[failure.to_string(), format!("{failure:?}")]);
}

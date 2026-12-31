//! User Story 3 (spec 008): interruption checks catch what they should, and every failure repeats (FR-015 to FR-018,
//! SC-005, SC-006). All data is made up.

use kafkade_testkit::interrupt::{self, FailureKind, Interruption, STOP_VAR, Stop};
use kafkade_testkit::this_test;
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const MARKER: &str = "KTKMARK7Q2X9ZZ";
const UNUSED: &str = "KTKNEVERWRITTEN01";

/// A folder the parent and its children share, outside every run's folder: the setup writes its path into the run's
/// folder, since a child's temporary folder differs.
fn outside(test: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "kafkade-testkit-int-{}-{}",
        std::process::id(),
        test.replace("::", "-")
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn shared(dir: &Path) -> PathBuf {
    PathBuf::from(fs::read_to_string(dir.join("outside.txt")).unwrap())
}

fn note_outside(shared: &Path) -> impl Fn(&Path) + 'static {
    let shared = shared.to_path_buf();
    move |dir| fs::write(dir.join("outside.txt"), shared.to_str().unwrap()).unwrap()
}

fn append(file: &Path, line: &str) {
    let mut text = fs::read_to_string(file).unwrap_or_default();
    text.push_str(line);
    text.push('\n');
    fs::write(file, text).unwrap();
}

fn kind(result: Result<interrupt::Summary, interrupt::Failure>) -> FailureKind {
    match result {
        Ok(summary) => panic!("expected a failure, got {summary:?}"),
        Err(failure) => {
            failure.discard_folder();
            failure.kind
        }
    }
}

#[test]
fn every_point_and_seeded_tick_is_stopped_at_and_checked() {
    let test = this_test!();
    let out = outside(&test);
    let summary = Interruption::new()
        .setup(note_outside(&out))
        .operation(|dir| {
            let mut conn = Connection::open(dir.join("v.db")).unwrap();
            conn.progress_handler(
                1,
                Some(|| {
                    interrupt::tick();
                    false
                }),
            )
            .unwrap();
            interrupt::point("before");
            conn.execute_batch("CREATE TABLE t (x); INSERT INTO t VALUES (1), (2), (3);")
                .unwrap();
            interrupt::point("repeated");
            interrupt::point("repeated");
        })
        .check(|dir, stop| {
            append(&shared(dir).join("stops"), &format!("{stop:?}"));
            Ok(())
        })
        .marker(UNUSED)
        .expect_points(&["before", "repeated", "repeated"])
        .expect_ticks()
        .run(&test);
    assert_eq!(summary.points, 3);
    assert!(summary.ticks > 0);
    assert_eq!(summary.runs, 32);
    let stops = fs::read_to_string(out.join("stops")).unwrap();
    let lines: Vec<&str> = stops.lines().collect();
    assert_eq!(lines[0], "Finished");
    assert_eq!(
        &lines[1..4],
        [
            r#"Point("before#1")"#,
            r#"Point("repeated#1")"#,
            r#"Point("repeated#2")"#
        ]
    );
    assert_eq!(lines.len(), 4 + 32);
    assert!(lines[4..].iter().all(|l| l.starts_with("Tick(")));
    let _ = fs::remove_dir_all(out);
}

#[test]
fn missing_points_fail() {
    let result = Interruption::new()
        .operation(|_| interrupt::point("only this one"))
        .may_be_empty()
        .marker(UNUSED)
        .expect_points(&["only this one", "and another"])
        .try_run(&this_test!());
    assert!(matches!(kind(result), FailureKind::MissingPoints));
}

#[test]
fn points_out_of_order_fail() {
    let result = Interruption::new()
        .operation(|_| {
            interrupt::point("second");
            interrupt::point("first");
        })
        .may_be_empty()
        .marker(UNUSED)
        .expect_points(&["first", "second"])
        .try_run(&this_test!());
    assert!(matches!(kind(result), FailureKind::MissingPoints));
}

#[test]
fn no_tick_fails_when_ticks_are_expected() {
    let result = Interruption::new()
        .operation(|_| interrupt::point("a point"))
        .may_be_empty()
        .marker(UNUSED)
        .expect_ticks()
        .try_run(&this_test!());
    assert!(matches!(kind(result), FailureKind::NoTicks));
}

#[test]
fn an_operation_with_nothing_to_stop_at_fails_unless_only_its_end_counts() {
    let make = || {
        Interruption::new()
            .operation(|dir| fs::write(dir.join("a.txt"), b"made-up").unwrap())
            .marker(UNUSED)
    };
    let test = this_test!();
    assert!(matches!(
        kind(make().try_run(&test)),
        FailureKind::NothingToStopAt
    ));
    let summary = make().only_finished().run(&test);
    assert_eq!((summary.points, summary.ticks), (0, 0));
}

#[test]
fn plaintext_left_on_disk_fails_by_the_scan() {
    let result = Interruption::new()
        .operation(|dir| {
            // Broken on purpose: writes the content in the clear before "encrypting" it.
            fs::write(dir.join("draft.tmp"), format!("made-up note {MARKER}")).unwrap();
            interrupt::point("before encrypting");
            fs::remove_file(dir.join("draft.tmp")).unwrap();
        })
        .may_be_empty()
        .marker(MARKER)
        .try_run(&this_test!());
    let FailureKind::Scan(report) = kind(result) else {
        panic!("expected the scan to fail");
    };
    assert_eq!(report.findings()[0].path, "draft.tmp");
}

#[test]
fn the_scan_runs_before_the_check_can_clean_up() {
    let result = Interruption::new()
        .operation(|dir| {
            fs::write(dir.join("v.db-journal"), format!("made-up page {MARKER}")).unwrap();
            interrupt::point("with a leaked journal");
            fs::remove_file(dir.join("v.db-journal")).unwrap();
        })
        // Reopening a library removes its journal; a scan after it would miss the leak.
        .check(|dir, _| {
            let _ = fs::remove_file(dir.join("v.db-journal"));
            Ok(())
        })
        .marker(MARKER)
        .try_run(&this_test!());
    assert!(matches!(kind(result), FailureKind::Scan(_)));
}

#[test]
fn a_witness_catches_a_replaced_file() {
    let result = Interruption::new()
        .setup(|dir| fs::write(dir.join("library.db"), [1u8; 64]).unwrap())
        .operation(|dir| {
            interrupt::point("before");
            fs::remove_file(dir.join("library.db")).unwrap();
            fs::write(dir.join("library.db"), [2u8; 64]).unwrap();
        })
        .marker(UNUSED)
        .witness("library.db")
        .try_run(&this_test!());
    assert!(matches!(kind(result), FailureKind::WitnessChanged));
}

#[test]
fn a_witness_catches_a_removed_file() {
    let result = Interruption::new()
        .setup(|dir| fs::write(dir.join("library.db"), [1u8; 64]).unwrap())
        .operation(|dir| {
            interrupt::point("before");
            fs::remove_file(dir.join("library.db")).unwrap();
            fs::write(dir.join("other"), b"made-up").unwrap();
        })
        .marker(UNUSED)
        .witness("library.db")
        .try_run(&this_test!());
    assert!(matches!(kind(result), FailureKind::WitnessMissing));
}

#[test]
fn ticks_that_end_early_on_a_replay_are_not_repeatable() {
    let test = this_test!();
    let out = outside(&test);
    let result = Interruption::new()
        .setup({
            let out = out.clone();
            move |dir| {
                note_outside(&out)(dir);
                // The first run, which counts the ticks, sees 10; every later run sees 3.
                let first = !out.join("counted").exists();
                fs::write(out.join("counted"), b"").unwrap();
                fs::write(dir.join("ticks"), if first { "10" } else { "3" }).unwrap();
            }
        })
        .operation(|dir| {
            let n: u32 = fs::read_to_string(dir.join("ticks"))
                .unwrap()
                .parse()
                .unwrap();
            for _ in 0..n {
                interrupt::tick();
            }
        })
        .may_be_empty()
        .marker(UNUSED)
        .try_run(&test);
    assert!(matches!(kind(result), FailureKind::NotRepeatable));
    let _ = fs::remove_dir_all(out);
}

#[test]
#[should_panic(expected = "an interruption check needs a marker or a secret")]
fn a_single_stop_needs_a_marker_or_secret_too() {
    let _ = Interruption::new()
        .operation(|_| interrupt::point("a point"))
        .try_run_stop(&this_test!(), &Stop::Finished);
}

#[test]
fn a_wrong_test_name_is_reported() {
    let result = Interruption::new()
        .operation(|_| interrupt::point("a point"))
        .may_be_empty()
        .marker(UNUSED)
        .try_run("no_such_test");
    assert!(matches!(kind(result), FailureKind::ChildDidntRunTest));
}

#[test]
fn an_operation_that_panics_fails_and_says_nothing_of_it() {
    let result = Interruption::new()
        .operation(|_| {
            println!("{MARKER} on standard output");
            eprintln!("{MARKER} on standard error");
            panic!("{MARKER} in a panic");
        })
        .may_be_empty()
        .marker(UNUSED)
        .try_run(&this_test!());
    let failure = result.unwrap_err();
    failure.discard_folder();
    assert!(matches!(failure.kind, FailureKind::ChildFailed));
    let text = format!("{failure} {failure:?}");
    assert!(!text.to_ascii_uppercase().contains(MARKER), "{text}");
}

#[test]
fn a_run_past_its_timeout_is_stopped() {
    let start = Instant::now();
    let result = Interruption::new()
        .operation(|_| std::thread::sleep(Duration::from_secs(30)))
        .may_be_empty()
        .marker(UNUSED)
        .timeout(Duration::from_secs(1))
        .try_run(&this_test!());
    assert!(matches!(kind(result), FailureKind::TimedOut));
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_check_s_code_is_reported_and_nothing_it_prints() {
    let result = Interruption::new()
        .operation(|_| interrupt::point("a point"))
        .check(|_, stop| {
            eprintln!("{MARKER} printed by the check");
            if *stop == Stop::Finished {
                Ok(())
            } else {
                Err("made-up-code")
            }
        })
        .may_be_empty()
        .marker(UNUSED)
        .try_run(&this_test!());
    let failure = result.unwrap_err();
    failure.discard_folder();
    assert!(matches!(&failure.kind, FailureKind::Check(code) if code == "made-up-code"));
    let text = format!("{failure} {failure:?}");
    assert!(!text.to_ascii_uppercase().contains(MARKER), "{text}");
}

#[test]
fn a_check_that_panics_fails_without_its_message() {
    let result = Interruption::new()
        .operation(|_| interrupt::point("a point"))
        .check(|_, _| panic!("{MARKER} in the check's panic"))
        .may_be_empty()
        .marker(UNUSED)
        .try_run(&this_test!());
    let failure = result.unwrap_err();
    failure.discard_folder();
    assert!(matches!(failure.kind, FailureKind::CheckPanicked));
    let text = format!("{failure} {failure:?}");
    assert!(!text.to_ascii_uppercase().contains(MARKER), "{text}");
}

/// Run only from `a_stop_named_for_a_test_runs_only_there`, with `KAFKADE_TESTKIT_STOP` set.
#[test]
#[ignore = "run by another test, with KAFKADE_TESTKIT_STOP set"]
fn replay_target() {
    let test = this_test!();
    let result = Interruption::new()
        .operation(|_| {
            for _ in 0..5 {
                interrupt::tick();
            }
        })
        .may_be_empty()
        .marker(UNUSED)
        .try_run(&test);
    // One of the runs that start this test expects it to fail; it leaves no folder behind.
    let summary = match result {
        Ok(summary) => summary,
        Err(failure) => {
            failure.discard_folder();
            panic!("{failure}");
        }
    };
    let named = std::env::var(STOP_VAR).is_ok_and(|v| v.starts_with(&format!("{test}@")));
    assert_eq!(summary.replayed, named);
    if !named {
        assert_eq!(summary.runs, 32);
    }
}

#[test]
fn a_stop_named_for_a_test_runs_only_there() {
    let exe = std::env::current_exe().unwrap();
    for (stop, ok) in [
        ("replay_target@tick:3", true),
        ("replay_target@tick:9", false),
        ("another_test@tick:9", true),
    ] {
        let status = Command::new(&exe)
            .args(["replay_target", "--exact", "--ignored", "--test-threads=1"])
            .env(STOP_VAR, stop)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        assert_eq!(status.success(), ok, "{stop}");
    }
}

/// A made-up key that differs in every run, as a library's random key does.
fn a_new_key() -> Vec<u8> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    (0..32u8)
        .map(|i| (nanos >> (u32::from(i % 16) * 8)) as u8 ^ i.wrapping_mul(37) ^ 0x5a)
        .collect()
}

/// Spec 012, O9: a secret the run creates, named by `secrets_from` after the run, is scanned for, and never shown.
#[test]
fn secrets_a_run_creates_are_scanned_for_when_named_after_the_run() {
    let make = || {
        Interruption::new()
            .operation(|dir| {
                // Broken on purpose: leaves its raw key on disk.
                fs::write(dir.join("key.bin"), a_new_key()).unwrap();
                interrupt::point("after the key is written");
            })
            .may_be_empty()
            .marker(UNUSED)
    };
    let test = this_test!();
    // Without the run's key, the scan has nothing of it to find.
    make().run(&test);

    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<u8>::new()));
    let remembered = seen.clone();
    let result = make()
        .secrets_from(move |dir| {
            let Ok(key) = fs::read(dir.join("key.bin")) else {
                return Vec::new();
            };
            *remembered.lock().unwrap() = key.clone();
            vec![key]
        })
        .try_run(&test);
    let FailureKind::Scan(report) = kind(result) else {
        panic!("expected the scan to find the run's key");
    };
    assert_eq!(report.findings()[0].path, "key.bin");
    let key = seen.lock().unwrap().clone();
    let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
    for text in [format!("{report}"), format!("{report:?}")] {
        assert!(!text.contains(&hex), "the key shows: {text}");
    }
}

//! The lease on a library's path, between processes and within one (spec 011, rows L32 to L36 and FR-015). Runs in
//! both builds: the lease never opens the library.

mod common;
use common::*;
use kafkade_store::{Lease, LeaseError, LibraryPaths};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

const CHILD: &str = "KAFKADE_STORE_LEASE_CHILD";
const CHILD_DB: &str = "KAFKADE_STORE_LEASE_CHILD_DB";
const CHILD_SIGNALS: &str = "KAFKADE_STORE_LEASE_CHILD_SIGNALS";

/// How long a test waits for a lease another holder has. Long enough to be a real wait, short enough to keep the
/// suite quick.
const WAIT: Duration = Duration::from_millis(200);

/// Runs only as the child of `held_by_another_process`: takes the lease it is asked to, says so, and holds it until
/// the parent says it is done, or until it is killed.
#[test]
fn child_holding_a_lease() {
    let (Ok(mode), Ok(db), Ok(signals)) = (
        std::env::var(CHILD),
        std::env::var(CHILD_DB),
        std::env::var(CHILD_SIGNALS),
    ) else {
        return;
    };
    let db = Path::new(&db);
    let lease = match mode.as_str() {
        "exclusive" => Lease::exclusive(db, Duration::ZERO),
        "shared" => Lease::shared(db, Duration::ZERO),
        other => panic!("unknown mode: {other}"),
    }
    .expect("take the lease");
    let signals = Path::new(&signals);
    fs::write(signals.join("ready"), b"").expect("say ready");
    let started = Instant::now();
    while !signals.join("done").exists() {
        assert!(
            started.elapsed().as_secs() < 60,
            "the parent never finished"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    drop(lease);
}

/// A child process holding the lease on `db` in `mode`, until dropped or killed.
struct Holder {
    child: Child,
    signals: TempDir,
}

impl Holder {
    fn start(db: &Path, mode: &str) -> Holder {
        let signals = TempDir::new();
        let child = Command::new(std::env::current_exe().expect("this test binary"))
            .args(["--exact", "child_holding_a_lease", "--nocapture"])
            .env(CHILD, mode)
            .env(CHILD_DB, db)
            .env(CHILD_SIGNALS, signals.path())
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("start the child");
        let started = Instant::now();
        while !signals.path().join("ready").exists() {
            assert!(
                started.elapsed().as_secs() < 60,
                "the child never got ready"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        Holder { child, signals }
    }

    fn kill(mut self) {
        self.child.kill().expect("kill the child");
        self.child.wait().expect("wait for the child");
    }
}

impl Drop for Holder {
    fn drop(&mut self) {
        let _ = fs::write(self.signals.path().join("done"), b"");
        let _ = self.child.wait();
    }
}

fn lease_file(db: &Path) -> PathBuf {
    LibraryPaths::new(db)
        .expect("a file name")
        .lease()
        .to_path_buf()
}

/// Takes the lease with `take`, expects `Busy`, and checks the wait was about `WAIT`.
fn busy_after_the_wait(take: impl FnOnce() -> Result<Lease, LeaseError>, what: &str) {
    let started = Instant::now();
    let result = take();
    let waited = started.elapsed();
    assert_eq!(result.err(), Some(LeaseError::Busy), "{what}");
    assert!(waited >= WAIT, "{what}: gave up after {waited:?}");
    assert!(
        waited < WAIT + Duration::from_secs(2),
        "{what}: waited {waited:?}"
    );
}

#[test]
fn l32_another_process_holding_the_lease_makes_an_exclusive_take_busy() {
    for mode in ["exclusive", "shared"] {
        let dir = TempDir::new();
        let holder = Holder::start(&dir.db(), mode);
        busy_after_the_wait(|| Lease::exclusive(&dir.db(), WAIT), mode);
        drop(holder);
        Lease::exclusive(&dir.db(), WAIT).expect("free once the holder lets go");
    }
}

#[test]
fn l32_another_process_holding_it_exclusively_makes_a_shared_take_busy() {
    let dir = TempDir::new();
    let holder = Holder::start(&dir.db(), "exclusive");
    busy_after_the_wait(|| Lease::shared(&dir.db(), WAIT), "shared");
    drop(holder);
}

#[test]
fn l32_a_second_lease_in_the_same_process_waits_too() {
    let dir = TempDir::new();
    let first = Lease::exclusive(&dir.db(), Duration::ZERO).unwrap();
    busy_after_the_wait(|| Lease::exclusive(&dir.db(), WAIT), "exclusive");
    busy_after_the_wait(|| Lease::shared(&dir.db(), WAIT), "shared");
    drop(first);
    let shared = Lease::shared(&dir.db(), Duration::ZERO).unwrap();
    busy_after_the_wait(
        || Lease::exclusive(&dir.db(), WAIT),
        "exclusive after shared",
    );
    drop(shared);
}

#[test]
fn l33_shared_holders_share() {
    let dir = TempDir::new();
    let holder = Holder::start(&dir.db(), "shared");
    let here = Lease::shared(&dir.db(), Duration::ZERO).expect("shared beside another process");
    let again = Lease::shared(&dir.db(), Duration::ZERO).expect("and again in this process");
    drop((here, again));
    drop(holder);
}

#[test]
fn l34_a_killed_holder_leaves_the_lease_free() {
    let dir = TempDir::new();
    let holder = Holder::start(&dir.db(), "exclusive");
    assert_eq!(
        Lease::exclusive(&dir.db(), Duration::ZERO).err(),
        Some(LeaseError::Busy)
    );
    holder.kill();
    Lease::exclusive(&dir.db(), Duration::ZERO).expect("free after the holder was killed");
}

#[test]
fn a_zero_wait_tries_once() {
    let dir = TempDir::new();
    let _held = Lease::exclusive(&dir.db(), Duration::ZERO).unwrap();
    let started = Instant::now();
    assert_eq!(
        Lease::exclusive(&dir.db(), Duration::ZERO).err(),
        Some(LeaseError::Busy)
    );
    assert!(started.elapsed() < Duration::from_millis(50));
}

#[test]
fn fr015_a_fresh_folder_gets_only_the_empty_lease_file() {
    for exclusive in [true, false] {
        let dir = TempDir::new();
        let lease = if exclusive {
            Lease::exclusive(&dir.db(), Duration::ZERO)
        } else {
            Lease::shared(&dir.db(), Duration::ZERO)
        }
        .expect("a lease where no library has ever been");
        assert_eq!(snapshot(dir.path()).names(), ["library.db.lease"]);
        assert_eq!(fs::metadata(lease_file(&dir.db())).unwrap().len(), 0);
        drop(lease);
        assert_eq!(
            snapshot(dir.path()).names(),
            ["library.db.lease"],
            "the lease's file stays"
        );
    }
}

#[test]
fn l36_a_missing_folder_is_refused_and_nothing_is_created() {
    let dir = TempDir::new();
    let db = dir.path().join("missing").join("library.db");
    let before = snapshot(dir.path());
    assert_eq!(
        Lease::exclusive(&db, Duration::ZERO).err(),
        Some(LeaseError::File(std::io::ErrorKind::NotFound))
    );
    assert_eq!(
        Lease::shared(&db, Duration::ZERO).err(),
        Some(LeaseError::File(std::io::ErrorKind::NotFound))
    );
    assert_eq!(snapshot(dir.path()), before);
}

#[test]
fn a_lease_shows_no_path() {
    let dir = TempDir::new();
    let lease = Lease::exclusive(&dir.db(), Duration::ZERO).unwrap();
    let shown = format!("{lease:?}");
    assert!(!shown.contains("library"), "{shown}");
    assert!(!shown.contains(&*dir.path().to_string_lossy()), "{shown}");
}

#[test]
fn a_wait_too_large_for_the_clock_doesnt_panic() {
    let dir = TempDir::new();
    let lease = Lease::exclusive(&dir.db(), Duration::MAX).expect("free, so taken at once");
    drop(lease);
    Lease::shared(&dir.db(), Duration::MAX).expect("and shared");
}

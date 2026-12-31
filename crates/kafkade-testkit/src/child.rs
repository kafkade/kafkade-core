//! A second process for tests (spec 012, O10). The parent re-runs one of the test binary's own tests as a child, with
//! a role and a folder; the child does what its role says, such as holding a library open, says it is ready, and
//! waits until the parent is done. Nothing here opens a library: the app's child test does that.
//!
//! ```no_run
//! use kafkade_testkit::child::{self, Child};
//!
//! #[test]
//! fn child_holding_a_library() {
//!     let Some((role, dir)) = child::role() else { return };
//!     // Open and hold what `role` names in `dir`...
//!     child::ready();
//!     child::wait_until_done();
//! }
//!
//! #[test]
//! fn a_held_library_is_busy() {
//!     let dir = std::env::temp_dir();
//!     let _held = Child::start("child_holding_a_library", "write", &dir);
//!     // ...this process now finds the library busy.
//! }
//! ```

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const ROLE_VAR: &str = "KAFKADE_TESTKIT_CHILD_ROLE";
const DIR_VAR: &str = "KAFKADE_TESTKIT_CHILD_DIR";
const SIGNALS_VAR: &str = "KAFKADE_TESTKIT_CHILD_SIGNALS";

/// How long either side waits for the other.
const LIMIT: Duration = Duration::from_secs(60);

/// The parent's side of a child process. Dropping it, also while the test panics, tells the child it is done and
/// waits for it to end; a child that failed fails the test then.
#[derive(Debug)]
pub struct Child {
    process: std::process::Child,
    signals: PathBuf,
    killed: bool,
}

impl Child {
    /// Re-runs `test`, the name of one of this test binary's tests as `this_test!()` gives it, as a child with `role`
    /// and `dir`, and waits until it says it is ready. Panics if it ends or takes longer than 60 seconds first.
    pub fn start(test: &str, role: &str, dir: &Path) -> Child {
        let signals = std::env::temp_dir().join(format!(
            "kafkade-testkit-child-signals-{}-{}",
            std::process::id(),
            unique()
        ));
        fs::create_dir_all(&signals).expect("make the signals folder");
        let process = Command::new(std::env::current_exe().expect("this test binary"))
            .args(["--exact", test, "--nocapture", "--test-threads=1"])
            .env(ROLE_VAR, role)
            .env(DIR_VAR, dir)
            .env(SIGNALS_VAR, &signals)
            .stdout(Stdio::null())
            .spawn()
            .expect("start the child");
        let mut child = Child {
            process,
            signals,
            killed: false,
        };
        let started = Instant::now();
        while !child.signals.join("ready").exists() {
            if let Ok(Some(status)) = child.process.try_wait() {
                panic!("the child ended before it was ready: {status}");
            }
            assert!(started.elapsed() < LIMIT, "the child never got ready");
            std::thread::sleep(Duration::from_millis(10));
        }
        child
    }
}

impl Child {
    /// Kills the child, as if its process crashed, and waits for it to end.
    pub fn kill(mut self) {
        self.killed = true;
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

impl Drop for Child {
    /// Tells the child it is done and waits for it. A child that failed, such as by panicking after it was ready, fails
    /// the test here, unless the test is already failing or the child was killed on purpose.
    fn drop(&mut self) {
        let _ = fs::write(self.signals.join("done"), b"");
        let status = self.process.wait();
        let _ = fs::remove_dir_all(&self.signals);
        if !self.killed && !std::thread::panicking() {
            match status {
                Ok(status) => assert!(status.success(), "the child failed: {status}"),
                Err(e) => panic!("couldn't wait for the child: {e}"),
            }
        }
    }
}

/// In a child: the role and folder it was started with. `None` in a normal run.
pub fn role() -> Option<(String, PathBuf)> {
    let role = std::env::var(ROLE_VAR).ok()?;
    let dir = std::env::var_os(DIR_VAR)?;
    Some((role, PathBuf::from(dir)))
}

/// In a child: tells the parent it holds what it was asked to.
pub fn ready() {
    fs::write(signals().join("ready"), b"").expect("say ready");
}

/// In a child: waits until the parent is done, at most 60 seconds.
pub fn wait_until_done() {
    let started = Instant::now();
    while !signals().join("done").exists() {
        assert!(started.elapsed() < LIMIT, "the parent never finished");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn signals() -> PathBuf {
    PathBuf::from(std::env::var_os(SIGNALS_VAR).expect("only in a child started by Child::start"))
}

fn unique() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| u64::from(d.subsec_nanos()))
        .unwrap_or(0);
    (nanos << 16) ^ NEXT.fetch_add(1, Ordering::Relaxed)
}

//! Interruption checks (spec 008, User Story 3, contracts/interruption.md).
//!
//! An operation runs again in a child process of the same test, and is stopped at each named point and at seeded
//! ticks. After each stop, the parent checks a witness, scans the run's folder for the markers and secrets, and then
//! runs the test's check in a second child, so nothing the check prints or panics with reaches the test's output.
//!
//! ```no_run
//! use kafkade_testkit::interrupt::{self, Interruption};
//! use kafkade_testkit::this_test;
//!
//! #[test]
//! fn saving_survives_every_stop() {
//!     Interruption::new()
//!         .setup(|dir| std::fs::write(dir.join("before.txt"), b"made-up").unwrap())
//!         .operation(|dir| {
//!             interrupt::point("before the write");
//!             std::fs::write(dir.join("after.txt"), b"made-up").unwrap();
//!             interrupt::point("after the write");
//!         })
//!         .check(|dir, _stop| if dir.join("before.txt").exists() { Ok(()) } else { Err("before-missing") })
//!         .marker("KTKMARK7Q2X9ZZ")
//!         .expect_points(&["before the write", "after the write"])
//!         .run(&this_test!());
//! }
//! ```

use crate::scan::{Report, Scan};
use std::fmt;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use zeroize::Zeroizing;

/// The start of every message a child sends on its standard error.
const FRAME: &[u8] = b"\x1ekafkade-testkit:";
const CHILD_VAR: &str = "KAFKADE_TESTKIT_CHILD";
const DIR_VAR: &str = "KAFKADE_TESTKIT_DIR";
const TEST_VAR: &str = "KAFKADE_TESTKIT_TEST";
/// How many seeded runs to make, 32 unless set.
pub const RUNS_VAR: &str = "KAFKADE_TESTKIT_RUNS";
/// The seed for the seeded runs, in decimal or `0x` hexadecimal, instead of the one made from the test's name.
pub const SEED_VAR: &str = "KAFKADE_TESTKIT_SEED";
/// `<test name>@point:<name>#<n>`, `<test name>@tick:<k>` or `<test name>@finished`: runs only that stop of that
/// test.
pub const STOP_VAR: &str = "KAFKADE_TESTKIT_STOP";
const DEFAULT_RUNS: u64 = 32;
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(60);

/// Where a run stopped.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Stop {
    /// At a named point: its name and which time it was reached, as `name#1`.
    Point(String),
    /// At the tick with this number, from 1.
    Tick(u64),
    /// Not stopped: the operation finished.
    Finished,
}

impl Stop {
    fn encode(&self) -> String {
        match self {
            Stop::Point(label) => format!("point:{label}"),
            Stop::Tick(k) => format!("tick:{k}"),
            Stop::Finished => "finished".to_owned(),
        }
    }

    fn decode(text: &str) -> Option<Stop> {
        if text == "finished" {
            Some(Stop::Finished)
        } else if let Some(k) = text.strip_prefix("tick:") {
            k.parse().ok().filter(|k| *k > 0).map(Stop::Tick)
        } else {
            text.strip_prefix("point:")
                .filter(|label| valid_label(label))
                .map(|label| Stop::Point(label.to_owned()))
        }
    }
}

impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Stop::Point(label) => write!(f, "point {label:?}"),
            Stop::Tick(k) => write!(f, "tick {k}"),
            Stop::Finished => f.write_str("the end, without a stop"),
        }
    }
}

/// Point names: ASCII letters, digits, spaces, `-`, `_` and `.`, so they can't carry data.
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 80
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" -_.".contains(&b))
}

fn valid_label(label: &str) -> bool {
    label
        .rsplit_once('#')
        .is_some_and(|(name, n)| valid_name(name) && n.parse::<u32>().is_ok_and(|n| n > 0))
}

/// What a child process was asked to do.
#[derive(Debug)]
enum Mode {
    /// Run the operation, stopping at this stop.
    Run(Stop),
    /// Run the test's check for this stop.
    Check(Stop),
}

fn mode() -> Option<&'static Mode> {
    static MODE: OnceLock<Option<Mode>> = OnceLock::new();
    MODE.get_or_init(|| {
        let text = std::env::var(CHILD_VAR).ok()?;
        if let Some(stop) = text.strip_prefix("run:") {
            Stop::decode(stop).map(Mode::Run)
        } else {
            text.strip_prefix("check:")
                .and_then(Stop::decode)
                .map(Mode::Check)
        }
    })
    .as_ref()
}

static TICKS: AtomicU64 = AtomicU64::new(0);
static POINTS: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn send(message: &str) {
    let mut err = io::stderr().lock();
    let mut line = FRAME.to_vec();
    line.extend_from_slice(message.as_bytes());
    line.push(b'\n');
    let _ = err.write_all(&line);
    let _ = err.flush();
}

/// Tells the parent the child has stopped, then waits to be killed.
fn halt() -> ! {
    send("stopped");
    loop {
        thread::park();
    }
}

/// A named point in the code under test. Does nothing unless this process is a child of an interruption check told
/// to stop here. `name` is a constant: ASCII letters, digits, spaces, `-`, `_` and `.`.
///
/// # Panics
///
/// In a child, if the name has other characters.
pub fn point(name: &'static str) {
    let Some(Mode::Run(target)) = mode() else {
        return;
    };
    assert!(
        valid_name(name),
        "a point's name may have only ASCII letters, digits, spaces, '-', '_' and '.'"
    );
    let label = {
        let mut points = POINTS.lock().unwrap_or_else(|e| e.into_inner());
        let n = points
            .iter()
            .filter(|p| p.rsplit_once('#').is_some_and(|(seen, _)| seen == name))
            .count()
            + 1;
        let label = format!("{name}#{n}");
        points.push(label.clone());
        label
    };
    if *target == Stop::Point(label) {
        halt();
    }
}

/// A tick, called often from the code under test, such as from SQLite's progress handler. Does nothing unless this
/// process is a child of an interruption check.
///
/// ```no_run
/// # fn f(conn: &mut rusqlite::Connection) -> rusqlite::Result<()> {
/// conn.progress_handler(1, Some(|| {
///     kafkade_testkit::interrupt::tick();
///     false
/// }))?;
/// # Ok(()) }
/// ```
pub fn tick() {
    let Some(Mode::Run(target)) = mode() else {
        return;
    };
    let k = TICKS.fetch_add(1, Ordering::SeqCst) + 1;
    if *target == Stop::Tick(k) {
        halt();
    }
}

/// The running test's name, as libtest knows it, for [`Interruption::run`]. Use it directly in the test function.
#[macro_export]
macro_rules! this_test {
    () => {{
        fn here() {}
        $crate::interrupt::test_name(::std::any::type_name_of_val(&here))
    }};
}

/// Turns `crate::module::test::here` into `module::test`. Used by [`this_test!`].
#[doc(hidden)]
pub fn test_name(path: &str) -> String {
    let path = path.strip_suffix("::here").unwrap_or(path);
    match path.split_once("::") {
        Some((_, rest)) => rest.to_owned(),
        None => path.to_owned(),
    }
}

type Action = Box<dyn Fn(&Path)>;
type CheckFn = Box<dyn Fn(&Path, &Stop) -> Result<(), &'static str>>;
type SecretsFn = Box<dyn Fn(&Path) -> Vec<Vec<u8>>>;

/// An interruption check: what to set up, the operation to stop, and what to check after each stop. One per test
/// function.
pub struct Interruption {
    setup: Option<Action>,
    operation: Option<Action>,
    check: Option<CheckFn>,
    markers: Vec<String>,
    secrets: Vec<Zeroizing<Vec<u8>>>,
    secrets_from: Option<SecretsFn>,
    extra_roots: Vec<PathBuf>,
    may_be_empty: bool,
    witness: Option<PathBuf>,
    expect_points: Vec<&'static str>,
    expect_ticks: bool,
    only_finished: bool,
    timeout: Duration,
}

impl fmt::Debug for Interruption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Interruption({} markers, {} secrets)",
            self.markers.len(),
            self.secrets.len()
        )
    }
}

impl Default for Interruption {
    fn default() -> Interruption {
        Interruption {
            setup: None,
            operation: None,
            check: None,
            markers: Vec::new(),
            secrets: Vec::new(),
            secrets_from: None,
            extra_roots: Vec::new(),
            may_be_empty: false,
            witness: None,
            expect_points: Vec::new(),
            expect_ticks: false,
            only_finished: false,
            timeout: DEFAULT_TIMEOUT,
        }
    }
}

impl Interruption {
    pub fn new() -> Interruption {
        Interruption::default()
    }

    /// Runs in the parent before each run, in the run's new, empty folder.
    pub fn setup(mut self, setup: impl Fn(&Path) + 'static) -> Interruption {
        self.setup = Some(Box::new(setup));
        self
    }

    /// Runs in the child, in the run's folder. It must be deterministic: one thread, made-up fixed data.
    pub fn operation(mut self, operation: impl Fn(&Path) + 'static) -> Interruption {
        self.operation = Some(Box::new(operation));
        self
    }

    /// Runs in a second child after each run, once the witness and the scan have passed. Returns `Ok`, or a fixed
    /// code that says what was wrong.
    pub fn check(
        mut self,
        check: impl Fn(&Path, &Stop) -> Result<(), &'static str> + 'static,
    ) -> Interruption {
        self.check = Some(Box::new(check));
        self
    }

    pub fn marker(mut self, marker: &str) -> Interruption {
        self.markers.push(marker.to_owned());
        self
    }

    pub fn secret(mut self, secret: &[u8]) -> Interruption {
        self.secrets.push(Zeroizing::new(secret.to_vec()));
        self
    }

    /// Secrets the run created, such as a random key, worked out from the run's folder. Runs in the parent before each
    /// stop's scan, on that run's folder; its secrets join that scan only, and are wiped after it. Each must be 16
    /// bytes or more, as every secret is (spec 012, O9).
    pub fn secrets_from(mut self, f: impl Fn(&Path) -> Vec<Vec<u8>> + 'static) -> Interruption {
        self.secrets_from = Some(Box::new(f));
        self
    }

    /// A folder below the run's folder to scan too, by its path relative to the run's folder.
    pub fn extra_root(mut self, relative: impl AsRef<Path>) -> Interruption {
        self.extra_roots.push(relative.as_ref().to_path_buf());
        self
    }

    /// The run's folder may hold no file when scanned, as before something is created.
    pub fn may_be_empty(mut self) -> Interruption {
        self.may_be_empty = true;
        self
    }

    /// A file, relative to the run's folder, whose first 16 bytes must be the same after every run, if it existed
    /// after the setup.
    pub fn witness(mut self, relative: impl AsRef<Path>) -> Interruption {
        self.witness = Some(relative.as_ref().to_path_buf());
        self
    }

    /// Named points the operation must reach, in this order.
    pub fn expect_points(mut self, names: &[&'static str]) -> Interruption {
        self.expect_points = names.to_vec();
        self
    }

    /// The operation must reach at least one tick.
    pub fn expect_ticks(mut self) -> Interruption {
        self.expect_ticks = true;
        self
    }

    /// The operation has no point or tick, so only its end is checked.
    pub fn only_finished(mut self) -> Interruption {
        self.only_finished = true;
        self
    }

    /// How long one run may take, 60 seconds unless set.
    pub fn timeout(mut self, timeout: Duration) -> Interruption {
        self.timeout = timeout;
        self
    }

    /// Runs every stop, and panics with the first failure.
    #[track_caller]
    pub fn run(self, test: &str) -> Summary {
        match self.try_run(test) {
            Ok(summary) => summary,
            Err(failure) => panic!("{failure}"),
        }
    }

    /// Runs every stop, and returns the first failure.
    ///
    /// # Panics
    ///
    /// If no operation, or no marker or secret, was given.
    pub fn try_run(self, test: &str) -> Result<Summary, Failure> {
        self.check_inputs();
        if let Some(mode) = mode() {
            self.child(test, mode);
        }

        if let Ok(replay) = std::env::var(STOP_VAR)
            && let Some(stop) = replay.strip_prefix(&format!("{test}@"))
        {
            let stop = Stop::decode(stop).expect("KAFKADE_TESTKIT_STOP names a stop");
            self.one(test, &stop, None)?;
            return Ok(Summary {
                replayed: true,
                ..Summary::default()
            });
        }

        let count = self.one(test, &Stop::Finished, None)?;
        let (ticks, labels) = count.unwrap_or_default();
        let fail = |kind| Failure {
            test: test.to_owned(),
            stop: Stop::Finished,
            detail: None,
            kind,
            folder: None,
        };
        let names: Vec<&str> = labels
            .iter()
            .filter_map(|l| l.rsplit_once('#').map(|(n, _)| n))
            .collect();
        let mut rest = names.iter();
        if !self
            .expect_points
            .iter()
            .all(|wanted| rest.any(|seen| seen == wanted))
        {
            return Err(fail(FailureKind::MissingPoints));
        }
        if self.expect_ticks && ticks == 0 {
            return Err(fail(FailureKind::NoTicks));
        }
        if ticks == 0 && labels.is_empty() && !self.only_finished {
            return Err(fail(FailureKind::NothingToStopAt));
        }
        for label in &labels {
            self.one(test, &Stop::Point(label.clone()), None)?;
        }
        let mut runs = 0;
        if ticks > 0 {
            let seed = seed(test);
            let wanted = std::env::var(RUNS_VAR)
                .ok()
                .and_then(|r| r.parse().ok())
                .unwrap_or(DEFAULT_RUNS);
            let mut state = seed;
            for run in 1..=wanted {
                let k = splitmix64(&mut state) % ticks + 1;
                let detail = format!("tick {k} of {ticks} (seed {seed:#x}, run {run})");
                self.one(test, &Stop::Tick(k), Some(detail))?;
                runs += 1;
            }
        }
        Ok(Summary {
            points: labels.len(),
            ticks,
            runs,
            replayed: false,
        })
    }

    /// Runs only `stop`, as `KAFKADE_TESTKIT_STOP` does: setup, the operation stopped there, then the witness, the
    /// scan and the check.
    ///
    /// # Panics
    ///
    /// If no operation, or no marker or secret, was given.
    pub fn try_run_stop(self, test: &str, stop: &Stop) -> Result<(), Failure> {
        self.check_inputs();
        if let Some(mode) = mode() {
            self.child(test, mode);
        }
        self.one(test, stop, None).map(|_| ())
    }

    fn check_inputs(&self) {
        assert!(
            self.operation.is_some(),
            "an interruption check needs an operation"
        );
        assert!(
            !self.markers.is_empty() || !self.secrets.is_empty() || self.secrets_from.is_some(),
            "an interruption check needs a marker or a secret"
        );
    }

    /// In a child: does what the parent asked, sends the result, and ends the process.
    fn child(&self, test: &str, mode: &Mode) -> ! {
        if std::env::var(TEST_VAR).as_deref() != Ok(test) {
            std::process::exit(3);
        }
        let dir = PathBuf::from(std::env::var_os(DIR_VAR).unwrap_or_default());
        send("started");
        match mode {
            Mode::Run(_) => {
                if let Some(operation) = &self.operation {
                    operation(&dir);
                }
                let points = POINTS
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .join("\x1f");
                send(&format!(
                    "finished ticks={} points={points}",
                    TICKS.load(Ordering::SeqCst)
                ));
            }
            Mode::Check(stop) => {
                let result = self
                    .check
                    .as_ref()
                    .map_or(Ok(()), |check| check(&dir, stop));
                match result {
                    Ok(()) => send("check ok"),
                    Err(code) => send(&format!("check failed {code}")),
                }
            }
        }
        std::process::exit(0);
    }

    /// One run: setup, the operation stopped at `stop`, then the witness, the scan and the check. For a run to the
    /// end, returns the ticks and points the operation reached.
    fn one(
        &self,
        test: &str,
        stop: &Stop,
        detail: Option<String>,
    ) -> Result<Option<(u64, Vec<String>)>, Failure> {
        let folder = RunFolder::new().expect("make a folder for the run");
        let fail = |kind, folder: &RunFolder| Failure {
            test: test.to_owned(),
            stop: stop.clone(),
            detail: detail.clone(),
            kind,
            folder: Some(folder.keep()),
        };
        if let Some(setup) = &self.setup {
            setup(&folder.path);
        }
        let witness = self.witness.as_ref().and_then(|relative| {
            let bytes = fs::read(folder.path.join(relative)).ok()?;
            Some((
                relative.clone(),
                bytes.into_iter().take(16).collect::<Vec<u8>>(),
            ))
        });

        let outcome = self
            .spawn(test, &format!("run:{}", stop.encode()), &folder.path)
            .map_err(|kind| fail(kind, &folder))?;
        let reached = match (stop, outcome.ended) {
            (_, Ended::NotStarted) => return Err(fail(FailureKind::ChildDidntRunTest, &folder)),
            (_, Ended::Bad) => return Err(fail(FailureKind::BadMessage, &folder)),
            (Stop::Finished, Ended::Finished(ticks, labels)) if outcome.success => {
                Some((ticks, labels))
            }
            (Stop::Point(_) | Stop::Tick(_), Ended::Stopped) => None,
            (Stop::Point(_) | Stop::Tick(_), Ended::Finished(..)) if outcome.success => {
                return Err(fail(FailureKind::NotRepeatable, &folder));
            }
            _ => return Err(fail(FailureKind::ChildFailed, &folder)),
        };

        if let Some((relative, before)) = &witness {
            match fs::read(folder.path.join(relative)) {
                Err(_) => return Err(fail(FailureKind::WitnessMissing, &folder)),
                Ok(after) if !after.starts_with(before) => {
                    return Err(fail(FailureKind::WitnessChanged, &folder));
                }
                Ok(_) => {}
            }
        }

        let report = self.scan(&folder.path);
        if !report.passed() {
            return Err(fail(FailureKind::Scan(Box::new(report)), &folder));
        }

        if self.check.is_some() {
            let checked = self
                .spawn(test, &format!("check:{}", stop.encode()), &folder.path)
                .map_err(|kind| fail(kind, &folder))?;
            match (&checked.ended, checked.checks.as_slice(), checked.success) {
                (Ended::NotStarted, ..) => {
                    return Err(fail(FailureKind::ChildDidntRunTest, &folder));
                }
                (_, [Ok(())], true) => {}
                (_, [Err(code)], true) => {
                    return Err(fail(FailureKind::Check(code.clone()), &folder));
                }
                (_, [], false) => return Err(fail(FailureKind::CheckPanicked, &folder)),
                _ => return Err(fail(FailureKind::BadMessage, &folder)),
            }
        }
        Ok(reached)
    }

    fn scan(&self, folder: &Path) -> Report {
        let mut scan = Scan::new();
        for marker in &self.markers {
            scan = scan.marker(marker);
        }
        for secret in &self.secrets {
            scan = scan.secret(secret);
        }
        let created: Vec<Zeroizing<Vec<u8>>> = self
            .secrets_from
            .as_ref()
            .map(|f| f(folder).into_iter().map(Zeroizing::new).collect())
            .unwrap_or_default();
        for secret in &created {
            assert!(
                secret.len() >= 16,
                "secrets_from gave a secret shorter than 16 bytes"
            );
            scan = scan.secret(secret);
        }
        scan = if self.may_be_empty {
            scan.root_may_be_empty(folder)
        } else {
            scan.root(folder)
        };
        for extra in &self.extra_roots {
            scan = scan.root_may_be_empty(folder.join(extra));
        }
        scan.run()
            .expect("the markers and secrets were checked when the scan was built")
    }

    /// Runs this test again in a child process in `mode`, and collects its framed messages. Every other line it
    /// prints is dropped.
    fn spawn(&self, test: &str, mode: &str, folder: &Path) -> Result<Outcome, FailureKind> {
        let tmp = folder.join("tmp");
        fs::create_dir_all(&tmp).map_err(|_| FailureKind::ChildFailed)?;
        let exe = std::env::current_exe().map_err(|_| FailureKind::ChildFailed)?;
        let mut child = Command::new(exe)
            .args([
                test,
                "--exact",
                "--include-ignored",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(CHILD_VAR, mode)
            .env(DIR_VAR, folder)
            .env(TEST_VAR, test)
            .env("TMPDIR", &tmp)
            .env("SQLITE_TMPDIR", &tmp)
            .env("TMP", &tmp)
            .env("TEMP", &tmp)
            .env("RUST_BACKTRACE", "0")
            .env_remove(STOP_VAR)
            .env_remove(RUNS_VAR)
            .env_remove(SEED_VAR)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|_| FailureKind::ChildFailed)?;

        let mut out = child.stdout.take().expect("piped");
        let drain = thread::spawn(move || {
            let _ = io::copy(&mut out, &mut io::sink());
        });
        let err = child.stderr.take().expect("piped");
        let (tx, rx) = mpsc::channel();
        let frames = thread::spawn(move || {
            let mut reader = BufReader::new(err);
            let mut line = Vec::new();
            while reader.read_until(b'\n', &mut line).unwrap_or(0) > 0 {
                if let Some(message) = line.strip_prefix(FRAME) {
                    let message = message.strip_suffix(b"\n").unwrap_or(message);
                    let _ = tx.send(String::from_utf8_lossy(message).into_owned());
                }
                line.clear();
            }
        });

        let deadline = Instant::now() + self.timeout;
        let mut collector = Collector::default();
        let status = loop {
            match rx.recv_timeout(Duration::from_millis(20)) {
                Ok(message) => {
                    collector.take(&message);
                    if collector.stopped {
                        stop_child(&mut child);
                        break None;
                    }
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Timeout | mpsc::RecvTimeoutError::Disconnected) => {}
            }
            if let Ok(Some(status)) = child.try_wait() {
                break Some(status);
            }
            if Instant::now() > deadline {
                stop_child(&mut child);
                let _ = frames.join();
                let _ = drain.join();
                return Err(FailureKind::TimedOut);
            }
        };
        let _ = frames.join();
        let _ = drain.join();
        for message in rx.try_iter() {
            collector.take(&message);
        }
        let success = status.is_some_and(|s| s.success());
        Ok(collector.outcome(success))
    }
}

/// Kills a child and waits for it to end.
fn stop_child(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// What a child said, gathered from its messages.
#[derive(Default)]
struct Collector {
    started: bool,
    stopped: bool,
    finished: Option<(u64, Vec<String>)>,
    checks: Vec<Result<(), String>>,
    bad: bool,
}

impl Collector {
    fn take(&mut self, message: &str) {
        match message {
            "started" if !self.started => self.started = true,
            "stopped" if self.started && !self.stopped => self.stopped = true,
            "check ok" if self.started => self.checks.push(Ok(())),
            _ => {
                if let Some(code) = message.strip_prefix("check failed ")
                    && self.started
                    && valid_code(code)
                {
                    self.checks.push(Err(code.to_owned()));
                } else if let Some(rest) = message.strip_prefix("finished ticks=")
                    && self.started
                    && self.finished.is_none()
                    && let Some((ticks, points)) = rest.split_once(" points=")
                    && let Ok(ticks) = ticks.parse()
                {
                    let labels: Vec<String> = if points.is_empty() {
                        Vec::new()
                    } else {
                        points.split('\x1f').map(str::to_owned).collect()
                    };
                    if labels.iter().all(|l| valid_label(l)) {
                        self.finished = Some((ticks, labels));
                    } else {
                        self.bad = true;
                    }
                } else {
                    self.bad = true;
                }
            }
        }
    }

    fn outcome(self, success: bool) -> Outcome {
        let ended = if self.bad {
            Ended::Bad
        } else if !self.started {
            Ended::NotStarted
        } else if self.stopped {
            Ended::Stopped
        } else if let Some((ticks, labels)) = self.finished {
            Ended::Finished(ticks, labels)
        } else {
            Ended::Exited
        };
        Outcome {
            ended,
            checks: if self.bad { Vec::new() } else { self.checks },
            success,
        }
    }
}

fn valid_code(code: &str) -> bool {
    !code.is_empty()
        && code.len() <= 64
        && code
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

struct Outcome {
    ended: Ended,
    checks: Vec<Result<(), String>>,
    success: bool,
}

enum Ended {
    NotStarted,
    Stopped,
    Finished(u64, Vec<String>),
    Exited,
    Bad,
}

/// What a passing check ran.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    /// Named points stopped at.
    pub points: usize,
    /// Ticks the operation reaches.
    pub ticks: u64,
    /// Seeded runs.
    pub runs: u64,
    /// Only the stop in `KAFKADE_TESTKIT_STOP` ran.
    pub replayed: bool,
}

/// Why an interruption check failed. Holds no text from the operation or the check, only a check's fixed code.
#[derive(Debug)]
pub struct Failure {
    pub test: String,
    pub stop: Stop,
    detail: Option<String>,
    pub kind: FailureKind,
    /// The run's folder, kept for a look.
    pub folder: Option<PathBuf>,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.detail {
            Some(detail) => writeln!(f, "{}: stopped at {detail}", self.test)?,
            None => writeln!(f, "{}: stopped at {}", self.test, self.stop)?,
        }
        writeln!(
            f,
            "repeat with {STOP_VAR}='{}@{}'",
            self.test,
            self.stop.encode()
        )?;
        write!(f, "{}", self.kind)?;
        if let Some(folder) = &self.folder {
            write!(f, "\nrun folder kept: {}", folder.display())?;
        }
        Ok(())
    }
}

impl std::error::Error for Failure {}

impl Failure {
    /// Removes the run's kept folder, for a test that expected this failure.
    pub fn discard_folder(&self) {
        if let Some(folder) = &self.folder {
            let _ = fs::remove_dir_all(folder);
        }
    }
}

/// What went wrong in a run.
#[derive(Debug)]
pub enum FailureKind {
    /// The test's check returned this code.
    Check(String),
    /// The test's check panicked.
    CheckPanicked,
    /// The witness file's first bytes changed.
    WitnessChanged,
    /// The witness file is gone.
    WitnessMissing,
    /// The scan didn't pass.
    Scan(Box<Report>),
    /// A replayed run ended before its stop.
    NotRepeatable,
    /// The run to the end didn't reach the expected points, in order.
    MissingPoints,
    /// The run to the end reached no tick.
    NoTicks,
    /// The operation has no point or tick, and the test didn't say only its end is checked.
    NothingToStopAt,
    /// The child didn't run the test: no `started` message.
    ChildDidntRunTest,
    /// The operation panicked, or the child exited unsuccessfully.
    ChildFailed,
    /// A child sent a malformed or repeated message, or no check result.
    BadMessage,
    /// A run passed its timeout.
    TimedOut,
}

impl fmt::Display for FailureKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FailureKind::Check(code) => write!(f, "the check failed: {code}"),
            FailureKind::CheckPanicked => f.write_str("the check failed"),
            FailureKind::WitnessChanged => f.write_str("the witness file changed"),
            FailureKind::WitnessMissing => f.write_str("the witness file is missing"),
            FailureKind::Scan(report) => write!(f, "the scan failed:\n{report}"),
            FailureKind::NotRepeatable => {
                f.write_str("not repeatable: the run ended before its stop")
            }
            FailureKind::MissingPoints => {
                f.write_str("the operation didn't reach the expected points, in order")
            }
            FailureKind::NoTicks => f.write_str("the operation reached no tick"),
            FailureKind::NothingToStopAt => {
                f.write_str("the operation has no point or tick to stop at")
            }
            FailureKind::ChildDidntRunTest => f.write_str(
                "the child didn't run the test: check the name given to run, from this_test!()",
            ),
            FailureKind::ChildFailed => f.write_str("the operation failed in the child"),
            FailureKind::BadMessage => f.write_str("a child sent a bad message"),
            FailureKind::TimedOut => f.write_str("a run timed out"),
        }
    }
}

/// The seed for a test: from `KAFKADE_TESTKIT_SEED`, or made from its name (plan P1).
fn seed(test: &str) -> u64 {
    if let Ok(text) = std::env::var(SEED_VAR) {
        let parsed = match text.strip_prefix("0x") {
            Some(hex) => u64::from_str_radix(hex, 16).ok(),
            None => text.parse().ok(),
        };
        if let Some(seed) = parsed {
            return seed;
        }
    }
    // FNV-1a, 64-bit.
    test.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// SplitMix64: a small, published generator. It chooses ticks; it protects nothing.
fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// A run's folder, removed when dropped unless kept.
struct RunFolder {
    path: PathBuf,
    keep: std::cell::Cell<bool>,
}

impl RunFolder {
    fn new() -> io::Result<RunFolder> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "kafkade-testkit-run-{}-{}-{nanos}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path)?;
        Ok(RunFolder {
            path,
            keep: std::cell::Cell::new(false),
        })
    }

    fn keep(&self) -> PathBuf {
        self.keep.set(true);
        self.path.clone()
    }
}

impl Drop for RunFolder {
    fn drop(&mut self) {
        if !self.keep.get() {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_names_drop_the_crate_and_the_helper() {
        assert_eq!(
            test_name("kafkade_store::create::interrupted::stops::here"),
            "create::interrupted::stops"
        );
        assert_eq!(test_name("interrupt::a_test::here"), "a_test");
        assert_eq!(
            this_test!(),
            "interrupt::tests::test_names_drop_the_crate_and_the_helper"
        );
    }

    #[test]
    fn stops_round_trip_and_refuse_odd_names() {
        for stop in [
            Stop::Point("put in place#2".to_owned()),
            Stop::Tick(17),
            Stop::Finished,
        ] {
            assert_eq!(Stop::decode(&stop.encode()), Some(stop));
        }
        assert_eq!(Stop::decode("tick:0"), None);
        assert_eq!(Stop::decode("point:no number"), None);
        assert_eq!(Stop::decode("point:a/b#1"), None);
    }

    #[test]
    fn seeds_are_fixed_per_name_and_spread() {
        assert_eq!(seed("a"), seed("a"));
        assert_ne!(seed("a"), seed("b"));
        let mut state = 1;
        let first = splitmix64(&mut state);
        let mut again = 1;
        assert_eq!(splitmix64(&mut again), first);
    }

    #[test]
    fn bad_messages_are_caught() {
        let mut c = Collector::default();
        c.take("started");
        c.take("check failed has spaces");
        assert!(c.bad);
        let mut c = Collector::default();
        c.take("started");
        c.take("finished ticks=3 points=a#1\x1fb#1");
        assert_eq!(c.finished, Some((3, vec!["a#1".into(), "b#1".into()])));
        let mut c = Collector::default();
        c.take("started");
        c.take("started");
        assert!(c.bad);
    }
}

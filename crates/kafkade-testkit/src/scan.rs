//! The plaintext scanner (spec 008, contracts/scanner.md).
//!
//! A scan reads every regular file under each root and searches it, and every file and folder name, for the markers
//! and secrets a test gives it. It passes only when it read everything it should have and found nothing.
//!
//! ```no_run
//! use kafkade_testkit::scan::Scan;
//!
//! let report = Scan::new()
//!     .marker("KTKMARK7Q2X9ZZ")
//!     .secret(&[7; 32])
//!     .root("/tmp/made-up-library")
//!     .run()
//!     .expect("valid inputs");
//! report.assert_passed();
//! ```

pub use crate::pattern::{Form, Pattern};
use crate::pattern::{InputError, Patterns, Searcher};
use crate::redact::Redactor;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;
use zeroize::Zeroizing;

/// How much of a file is read at a time.
const PIECE: usize = 1 << 20;

/// Why a file may hold plaintext on purpose. A fixed code, so no free text reaches a report.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reason {
    /// A copy the person asked for, such as an export.
    Export,
    /// A test's own plaintext input.
    Fixture,
    /// A file the system keeps there.
    System,
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Reason::Export => "export",
            Reason::Fixture => "fixture",
            Reason::System => "system",
        })
    }
}

/// Why a scan couldn't start. Names inputs by number, never by value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanError {
    /// The marker with this number is shorter than 12 characters, or has characters other than ASCII letters and
    /// digits.
    WeakMarker(usize),
    /// The secret with this number is shorter than 16 bytes.
    ShortSecret(usize),
    /// The exclusion with this number isn't a file under a root, or has a symbolic link below its root.
    BadExclusion(usize),
    /// No marker and no secret were given.
    NothingToFind,
    /// No root was given.
    NoRoots,
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScanError::WeakMarker(n) => write!(
                f,
                "marker {n} needs 12 or more ASCII letters or digits, and nothing else"
            ),
            ScanError::ShortSecret(n) => write!(f, "secret {n} needs 16 or more bytes"),
            ScanError::BadExclusion(n) => write!(
                f,
                "exclusion {n} must name a file under a root, with no symbolic link below the root"
            ),
            ScanError::NothingToFind => f.write_str("a scan needs a marker or a secret"),
            ScanError::NoRoots => f.write_str("a scan needs a folder to scan"),
        }
    }
}

impl std::error::Error for ScanError {}

impl From<InputError> for ScanError {
    fn from(e: InputError) -> ScanError {
        match e {
            InputError::WeakMarker(n) => ScanError::WeakMarker(n),
            InputError::ShortSecret(n) => ScanError::ShortSecret(n),
        }
    }
}

/// A place a marker or secret was found. The path is relative to its root, with any part that holds a marker or
/// secret hidden.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Finding {
    /// The root's number, from 1.
    pub root: usize,
    /// The file or folder, below the root.
    pub path: String,
    /// Which marker or secret.
    pub pattern: Pattern,
    /// How it was written there.
    pub form: Form,
}

/// Why a scan failed without a finding. Paths are relative to the root and hidden like a finding's.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScanFailure {
    /// The root is missing, or isn't a folder.
    RootMissing { root: usize },
    /// The root is a symbolic link.
    RootIsLink { root: usize },
    /// No regular file under the root was read, and it may not be empty.
    RootEmpty { root: usize },
    /// A folder couldn't be listed, or a file or entry couldn't be read.
    Unreadable { root: usize, path: String },
    /// A file changed or disappeared while it was read, or the folder's contents changed during the scan.
    Changed { root: usize, path: String },
    /// A FIFO, socket or device file that isn't excluded.
    NotRegular { root: usize, path: String },
}

impl fmt::Display for ScanFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScanFailure::RootMissing { root } => write!(f, "root {root}: missing or not a folder"),
            ScanFailure::RootIsLink { root } => write!(f, "root {root}: a symbolic link"),
            ScanFailure::RootEmpty { root } => write!(f, "root {root}: no file read"),
            ScanFailure::Unreadable { root, path } => write!(f, "root {root}, {path}: unreadable"),
            ScanFailure::Changed { root, path } => {
                write!(f, "root {root}, {path}: changed during the scan")
            }
            ScanFailure::NotRegular { root, path } => {
                write!(f, "root {root}, {path}: not a regular file")
            }
        }
    }
}

/// One root and what was read under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootSummary {
    /// Its number, from 1.
    pub number: usize,
    /// Its path as given, hidden like a finding's.
    pub path: String,
    /// Regular files read.
    pub files: u64,
    /// Bytes read.
    pub bytes: u64,
}

/// What a scan read and found. Holds no scanned content and no marker or secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    roots: Vec<RootSummary>,
    findings: Vec<Finding>,
    links: Vec<(usize, String)>,
    exclusions: Vec<(usize, String, Reason)>,
    failures: Vec<ScanFailure>,
}

/// The forms searched, as every report says.
pub const SEARCHED: &str = "Searched only: UTF-8, UTF-16LE and UTF-16BE text, file names, raw, hexadecimal, \
base64 and decimal bytes. Files deleted while open, compressed or transformed content aren't found.";

impl Report {
    /// True only with no findings and no failures.
    pub fn passed(&self) -> bool {
        self.findings.is_empty() && self.failures.is_empty()
    }

    /// Panics with the report unless it passed.
    #[track_caller]
    pub fn assert_passed(&self) {
        assert!(self.passed(), "the scan didn't pass:\n{self}");
    }

    pub fn roots(&self) -> &[RootSummary] {
        &self.roots
    }

    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    /// Symbolic links below a root, which weren't followed: root number and path.
    pub fn links(&self) -> &[(usize, String)] {
        &self.links
    }

    /// Files excluded: root number, path and reason.
    pub fn exclusions(&self) -> &[(usize, String, Reason)] {
        &self.exclusions
    }

    pub fn failures(&self) -> &[ScanFailure] {
        &self.failures
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for root in &self.roots {
            writeln!(
                f,
                "root {}: {} ({} files, {} bytes read)",
                root.number, root.path, root.files, root.bytes
            )?;
        }
        for finding in &self.findings {
            writeln!(
                f,
                "found: root {}, {}: {} as {}",
                finding.root, finding.path, finding.pattern, finding.form
            )?;
        }
        for (root, path) in &self.links {
            writeln!(f, "link not read: root {root}, {path}")?;
        }
        for (root, path, reason) in &self.exclusions {
            writeln!(f, "excluded: root {root}, {path} ({reason})")?;
        }
        for failure in &self.failures {
            writeln!(f, "failed: {failure}")?;
        }
        if self.passed() {
            writeln!(f, "Passed.")?;
        } else {
            writeln!(
                f,
                "Failed: {} findings, {} failures.",
                self.findings.len(),
                self.failures.len()
            )?;
        }
        write!(f, "{SEARCHED}")
    }
}

/// A scan to run: markers, secrets, roots and exclusions. Its `Debug` shows counts only.
#[derive(Default)]
pub struct Scan {
    markers: Vec<String>,
    secrets: Vec<Zeroizing<Vec<u8>>>,
    roots: Vec<(PathBuf, bool)>,
    exclusions: Vec<(PathBuf, Reason)>,
}

impl fmt::Debug for Scan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Scan({} markers, {} secrets, {} roots, {} exclusions)",
            self.markers.len(),
            self.secrets.len(),
            self.roots.len(),
            self.exclusions.len()
        )
    }
}

impl Scan {
    pub fn new() -> Scan {
        Scan::default()
    }

    /// A made-up marker: 12 or more ASCII letters or digits. Numbered from 1 in the order given.
    pub fn marker(mut self, marker: &str) -> Scan {
        self.markers.push(marker.to_owned());
        self
    }

    pub fn markers(self, markers: &[&str]) -> Scan {
        markers.iter().fold(self, |scan, m| scan.marker(m))
    }

    /// Made-up secret bytes: 16 or more. Numbered from 1 in the order given.
    pub fn secret(mut self, secret: &[u8]) -> Scan {
        self.secrets.push(Zeroizing::new(secret.to_vec()));
        self
    }

    pub fn secrets(self, secrets: &[&[u8]]) -> Scan {
        secrets.iter().fold(self, |scan, s| scan.secret(s))
    }

    /// A folder to scan, which must give at least one file read. Numbered from 1 in the order given.
    pub fn root(mut self, root: impl AsRef<Path>) -> Scan {
        self.roots.push((root.as_ref().to_path_buf(), false));
        self
    }

    /// A folder to scan that may have no files.
    pub fn root_may_be_empty(mut self, root: impl AsRef<Path>) -> Scan {
        self.roots.push((root.as_ref().to_path_buf(), true));
        self
    }

    /// A file under a root that may hold plaintext on purpose, by its exact path. Listed in the report.
    pub fn exclude(mut self, path: impl AsRef<Path>, reason: Reason) -> Scan {
        self.exclusions.push((path.as_ref().to_path_buf(), reason));
        self
    }

    /// Runs the scan. The roots must be kept still while it runs: nothing may write under them.
    pub fn run(&self) -> Result<Report, ScanError> {
        if self.markers.is_empty() && self.secrets.is_empty() {
            return Err(ScanError::NothingToFind);
        }
        if self.roots.is_empty() {
            return Err(ScanError::NoRoots);
        }
        let markers: Vec<&str> = self.markers.iter().map(String::as_str).collect();
        let secrets: Vec<&[u8]> = self.secrets.iter().map(|s| s.as_slice()).collect();
        let patterns = Patterns::new(&markers, &secrets)?;
        let searcher = Searcher::new(&patterns);
        let redactor = Redactor::new(&patterns, &searcher);

        let mut walk = Walk {
            patterns: &patterns,
            searcher: &searcher,
            redactor: &redactor,
            overlap: patterns.longest().saturating_sub(1),
            excluded: BTreeMap::new(),
            findings: BTreeSet::new(),
            links: Vec::new(),
            failures: Vec::new(),
            listing: BTreeMap::new(),
        };

        let mut resolved = Vec::new();
        for (i, (path, _)) in self.roots.iter().enumerate() {
            let root = i + 1;
            match resolve_root(path, root) {
                Ok(real) => resolved.push(Some(real)),
                Err(failure) => {
                    walk.failures.push(failure);
                    resolved.push(None);
                }
            }
        }
        for (j, (path, reason)) in self.exclusions.iter().enumerate() {
            let (root, real) = self
                .resolve_exclusion(path, &resolved)
                .ok_or(ScanError::BadExclusion(j + 1))?;
            walk.excluded.insert(real, (root, *reason));
        }

        let mut summaries = Vec::new();
        for (i, (path, may_be_empty)) in self.roots.iter().enumerate() {
            let root = i + 1;
            let mut summary = RootSummary {
                number: root,
                path: redactor.path(path),
                files: 0,
                bytes: 0,
            };
            if let Some(real) = &resolved[i] {
                walk.folder(root, real, real, &mut summary);
                if summary.files == 0 && !may_be_empty {
                    walk.failures.push(ScanFailure::RootEmpty { root });
                }
            }
            summaries.push(summary);
        }

        // A second listing: anything added, removed or changed since the first means the roots weren't still.
        let mut again = BTreeMap::new();
        for (i, real) in resolved.iter().enumerate() {
            if let Some(real) = real {
                list(i + 1, real, &mut again);
            }
        }
        let paths: BTreeSet<&PathBuf> = walk.listing.keys().chain(again.keys()).collect();
        let mut changed = Vec::new();
        for path in paths {
            let (first, second) = (walk.listing.get(path), again.get(path));
            if first.map(|e| e.1) != second.map(|e| e.1) {
                let root = first.or(second).map_or(1, |e| e.0);
                changed.push(ScanFailure::Changed {
                    root,
                    path: redactor.path(relative(path, &resolved[root - 1])),
                });
            }
        }
        walk.failures.extend(changed);

        let mut exclusions: Vec<(usize, String, Reason)> = walk
            .excluded
            .iter()
            .map(|(path, (root, reason))| {
                (
                    *root,
                    redactor.path(relative(path, &resolved[*root - 1])),
                    *reason,
                )
            })
            .collect();
        exclusions.sort();
        let mut failures = walk.failures;
        failures.sort();
        failures.dedup();
        Ok(Report {
            roots: summaries,
            findings: walk.findings.into_iter().collect(),
            links: walk.links,
            exclusions,
            failures,
        })
    }

    /// The exclusion's root and real path. Only the root is resolved; below it, the path is taken as written and may
    /// not pass through or be a symbolic link, so excluding a link never hides the file it points to.
    fn resolve_exclusion(
        &self,
        path: &Path,
        resolved: &[Option<PathBuf>],
    ) -> Option<(usize, PathBuf)> {
        for (i, (given, _)) in self.roots.iter().enumerate() {
            let Some(real) = &resolved[i] else { continue };
            let Ok(below) = path
                .strip_prefix(given)
                .or_else(|_| path.strip_prefix(real))
            else {
                continue;
            };
            let parts: Vec<_> = below.components().collect();
            if parts.is_empty() || !parts.iter().all(|c| matches!(c, Component::Normal(_))) {
                return None;
            }
            let mut current = real.clone();
            for (k, part) in parts.iter().enumerate() {
                current.push(part);
                let meta = fs::symlink_metadata(&current).ok()?;
                let last = k + 1 == parts.len();
                if meta.file_type().is_symlink() || (last == meta.is_dir()) {
                    return None;
                }
            }
            return Some((i + 1, current));
        }
        None
    }
}

/// A root's real path, or why it can't be scanned.
fn resolve_root(path: &Path, root: usize) -> Result<PathBuf, ScanFailure> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(ScanFailure::RootIsLink { root }),
        Ok(meta) if meta.is_dir() => {
            fs::canonicalize(path).map_err(|_| ScanFailure::RootMissing { root })
        }
        _ => Err(ScanFailure::RootMissing { root }),
    }
}

fn relative<'p>(path: &'p Path, root: &Option<PathBuf>) -> &'p Path {
    root.as_ref()
        .and_then(|r| path.strip_prefix(r).ok())
        .unwrap_or(path)
}

/// What a listing records of one entry: its kind and, for a file, its length and modification time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Entry {
    Folder,
    File(u64, Option<SystemTime>),
    Link,
    Other,
}

fn entry_of(meta: &fs::Metadata) -> Entry {
    let kind = meta.file_type();
    if kind.is_symlink() {
        Entry::Link
    } else if kind.is_dir() {
        Entry::Folder
    } else if kind.is_file() {
        Entry::File(meta.len(), meta.modified().ok())
    } else {
        Entry::Other
    }
}

/// Lists everything under `folder`, without following links, as the second listing.
fn list(root: usize, folder: &Path, out: &mut BTreeMap<PathBuf, (usize, Entry)>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if let Ok(meta) = fs::symlink_metadata(&path) {
            let kind = entry_of(&meta);
            out.insert(path.clone(), (root, kind));
            if kind == Entry::Folder {
                list(root, &path, out);
            }
        }
    }
}

struct Walk<'a> {
    patterns: &'a Patterns,
    searcher: &'a Searcher,
    redactor: &'a Redactor<'a>,
    overlap: usize,
    excluded: BTreeMap<PathBuf, (usize, Reason)>,
    findings: BTreeSet<Finding>,
    links: Vec<(usize, String)>,
    failures: Vec<ScanFailure>,
    /// The first listing: each entry's root and what it was.
    listing: BTreeMap<PathBuf, (usize, Entry)>,
}

impl Walk<'_> {
    fn shown(&self, path: &Path, real_root: &Path) -> String {
        self.redactor
            .path(path.strip_prefix(real_root).unwrap_or(path))
    }

    fn folder(&mut self, root: usize, real_root: &Path, folder: &Path, summary: &mut RootSummary) {
        let unreadable = |walk: &Self| ScanFailure::Unreadable {
            root,
            path: walk.shown(folder, real_root),
        };
        let entries = match fs::read_dir(folder) {
            Ok(entries) => entries,
            Err(_) => {
                self.failures.push(unreadable(self));
                return;
            }
        };
        let mut listed = Vec::new();
        for entry in entries {
            match entry {
                Ok(entry) => listed.push(entry),
                Err(_) => self.failures.push(unreadable(self)),
            }
        }
        listed.sort_by_key(fs::DirEntry::file_name);
        for entry in listed {
            let path = entry.path();
            let shown = self.shown(&path, real_root);
            if let Some(n) = self
                .patterns
                .marker_in_name(&entry.file_name().to_string_lossy())
            {
                self.findings.insert(Finding {
                    root,
                    path: shown.clone(),
                    pattern: Pattern::Marker(n),
                    form: Form::Name,
                });
            }
            let meta = match fs::symlink_metadata(&path) {
                Ok(meta) => meta,
                Err(_) => {
                    self.failures
                        .push(ScanFailure::Unreadable { root, path: shown });
                    continue;
                }
            };
            let kind = entry_of(&meta);
            self.listing.insert(path.clone(), (root, kind));
            match kind {
                Entry::Link => self.links.push((root, shown)),
                Entry::Folder => self.folder(root, real_root, &path, summary),
                Entry::File(..) if self.excluded.contains_key(&path) => {}
                Entry::File(..) => self.file(root, &path, shown, &meta, summary),
                Entry::Other if self.excluded.contains_key(&path) => {}
                Entry::Other => self
                    .failures
                    .push(ScanFailure::NotRegular { root, path: shown }),
            }
        }
    }

    fn file(
        &mut self,
        root: usize,
        path: &Path,
        shown: String,
        before: &fs::Metadata,
        summary: &mut RootSummary,
    ) {
        let read = self.read(root, path, &shown);
        #[cfg(test)]
        tests::after_read(path);
        let after = fs::symlink_metadata(path);
        match (read, after) {
            (Err(e), _) if e.kind() == io::ErrorKind::NotFound => {
                self.failures
                    .push(ScanFailure::Changed { root, path: shown });
            }
            (Err(_), _) => self
                .failures
                .push(ScanFailure::Unreadable { root, path: shown }),
            (Ok(_), Err(_)) => self
                .failures
                .push(ScanFailure::Changed { root, path: shown }),
            (Ok(bytes), Ok(after)) => {
                if entry_of(before) != entry_of(&after) || bytes != after.len() {
                    self.failures
                        .push(ScanFailure::Changed { root, path: shown });
                } else {
                    summary.files += 1;
                    summary.bytes += bytes;
                }
            }
        }
    }

    /// Reads a file in pieces, searching each with the end of the one before it. Returns the bytes read.
    fn read(&mut self, root: usize, path: &Path, shown: &str) -> io::Result<u64> {
        let mut file = File::open(path)?;
        let mut piece = vec![0u8; PIECE];
        let mut haystack: Vec<u8> = Vec::with_capacity(PIECE + self.overlap);
        let mut total = 0u64;
        loop {
            let n = match file.read(&mut piece) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            total += n as u64;
            haystack.extend_from_slice(&piece[..n]);
            let findings = &mut self.findings;
            self.searcher.find(&haystack, |pattern, form| {
                findings.insert(Finding {
                    root,
                    path: shown.to_owned(),
                    pattern,
                    form,
                });
            });
            let keep = self.overlap.min(haystack.len());
            haystack.drain(..haystack.len() - keep);
        }
        Ok(total)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::RefCell;

    type Hook = Box<dyn Fn(&Path)>;

    thread_local! {
        static AFTER_READ: RefCell<Option<Hook>> = const { RefCell::new(None) };
    }

    /// Called after each file is read, before it is checked for changes.
    pub(crate) fn after_read(path: &Path) {
        AFTER_READ.with(|hook| {
            if let Some(hook) = hook.borrow().as_ref() {
                hook(path);
            }
        });
    }

    fn with_hook<T>(hook: impl Fn(&Path) + 'static, f: impl FnOnce() -> T) -> T {
        AFTER_READ.with(|h| *h.borrow_mut() = Some(Box::new(hook)));
        let result = f();
        AFTER_READ.with(|h| *h.borrow_mut() = None);
        result
    }

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let path = std::env::temp_dir().join(format!(
                "kafkade-testkit-unit-{name}-{}",
                std::process::id()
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

    fn changed(report: &Report) -> Vec<String> {
        report
            .failures()
            .iter()
            .filter_map(|f| match f {
                ScanFailure::Changed { path, .. } => Some(path.clone()),
                _ => None,
            })
            .collect()
    }

    fn scan(folder: &Folder) -> Report {
        Scan::new()
            .marker("KTKMARK7Q2X9ZZ")
            .root(&folder.0)
            .run()
            .unwrap()
    }

    #[test]
    fn a_file_that_grows_while_read_fails_the_scan() {
        let folder = Folder::new("grows");
        let file = folder.0.join("a.txt");
        fs::write(&file, b"made-up text").unwrap();
        let report = with_hook(
            |path| {
                use std::io::Write;
                let mut f = fs::OpenOptions::new().append(true).open(path).unwrap();
                f.write_all(b" and more").unwrap();
            },
            || scan(&folder),
        );
        assert_eq!(changed(&report), ["a.txt"]);
        assert!(!report.passed());
    }

    #[test]
    fn a_file_removed_while_read_fails_the_scan() {
        let folder = Folder::new("removed");
        fs::write(folder.0.join("a.txt"), b"made-up text").unwrap();
        let report = with_hook(|path| fs::remove_file(path).unwrap(), || scan(&folder));
        assert_eq!(changed(&report), ["a.txt"]);
    }

    #[test]
    fn a_file_touched_while_read_fails_the_scan() {
        let folder = Folder::new("touched");
        let file = folder.0.join("a.txt");
        fs::write(&file, b"made-up text").unwrap();
        let report = with_hook(
            |path| {
                let later = SystemTime::now() + std::time::Duration::from_secs(60);
                fs::File::options()
                    .write(true)
                    .open(path)
                    .unwrap()
                    .set_modified(later)
                    .unwrap();
            },
            || scan(&folder),
        );
        assert_eq!(changed(&report), ["a.txt"]);
    }

    #[test]
    fn a_file_added_after_the_first_listing_fails_the_scan() {
        let folder = Folder::new("added");
        fs::write(folder.0.join("a.txt"), b"made-up text").unwrap();
        let late = folder.0.join("late.txt");
        let report = with_hook(
            move |_| {
                let _ = fs::write(&late, b"made-up text");
            },
            || scan(&folder),
        );
        assert_eq!(changed(&report), ["late.txt"]);
    }
}

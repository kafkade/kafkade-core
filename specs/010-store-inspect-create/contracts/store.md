# Contract: kafkade-store's interface after this feature

`open`, `Library`, `Library::repair_key_check`, `Opened`, `OpenError`, `Repair`, `KeyCheckState` and the migration
runner keep their signatures and behaviour, except that opening's read-only check no longer creates files for a
write-ahead-log library with a stray journal (FR-022, row L27), and opening no longer opens the database file outside
SQLite (FR-023, row L28). `create` changes (spec D1). Everything else is new. The values are
described in the [data model](../data-model.md); messages name states and stages only, never a path, key, key check
bytes or content.

## Names

```rust
/// The prefix, after the database's file name, of a database being created.
pub const CREATING: &str = ".creating-";
/// The prefix, after the database's file name, of a key check being written.
pub const WRITING_KEY_CHECK: &str = ".kchk.tmp-";

/// The paths of one library's files, from its database's path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryPaths { /* private */ }

impl LibraryPaths {
    /// `None` when `db` has no file name.
    pub fn new(db: &Path) -> Option<LibraryPaths>;
    pub fn database(&self) -> &Path;
    pub fn journal(&self) -> &Path;
    pub fn log(&self) -> &Path;
    pub fn log_index(&self) -> &Path;
    pub fn key_check(&self) -> &Path;
    /// The folder the library lives in.
    pub fn folder(&self) -> &Path;
    /// Which leftover `file_name`, a name in the folder, is, if any: only the exact generated names (the prefix, 16
    /// lowercase hexadecimal digits, and for a creation leftover an optional `-journal`), compared as bytes.
    pub fn leftover(&self, file_name: &OsStr) -> Option<Leftover>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Leftover {
    /// A database being created.
    Creating,
    /// That database's journal.
    CreatingJournal,
    /// A key check being written.
    WritingKeyCheck,
}
```

## Inspecting

```rust
/// What is at `path`, the database's path. Never creates, writes, repairs, renames or removes a file.
pub fn inspect(
    path: &Path,
    key: &DatabaseKey,
    app: &AppId,
    provider: Provider,
) -> Result<Inspection, OpenError>;

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Inspection {
    pub present: Present,
    /// `None` only when nothing has the key check's name. A key check that isn't a readable file is `NeedsRepair`.
    pub key_check: Option<KeyCheckState>,
    pub database: Database,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Present {
    pub database: bool,
    pub journal: bool,
    pub log: bool,
    pub log_index: bool,
    pub key_check: bool,
    pub creating: bool,
    pub creating_journal: bool,
    pub writing_key_check: bool,
}

impl Present {
    /// Any of the database, journal, log, log index or key check: "a library is here". Spec D2's rule reuses a saved
    /// key only when this is false.
    pub fn any_library_file(&self) -> bool;
    pub fn any_leftover(&self) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Database {
    Absent,
    /// The database's name is a link, a folder or anything but a regular file. Nothing was read through it.
    NotAFile,
    NotEncrypted,
    /// One of `OpenError::ProbablyWrongKey`, `ProbablyDamaged` or `WrongKeyOrDamaged`, as opening would say.
    DoesntOpen(OpenError),
    NeedsRepair(RepairReason),
    Readable(Header),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RepairReason {
    /// A rollback journal must be rolled back.
    RollbackJournal,
    /// A write-ahead log has no index beside it. An index of zeros is read, not reported.
    LogIndex,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Header {
    pub application_id: u32,
    pub user_version: u32,
    pub journal: JournalFormat,
    /// The schema has objects of its own.
    pub has_objects: bool,
}

impl Header {
    /// Where the library stands against `set`, as the runner would classify it. `Err` only for an invalid set.
    pub fn standing(&self, set: &MigrationSet) -> Result<Standing, StoreError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum JournalFormat {
    Rollback,
    WriteAhead,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Standing {
    NotStarted,
    PartWay { step: u32, last: u32 },
    Complete { step: u32 },
    Newer { found: u32, known: u32 },
    AnotherSet,
    UnmarkedNotEmpty,
    UnmarkedNumbered { found: u32 },
}
```

Errors: `UnsafeEngine(_)` before any file is touched, as rows L1 to L3 and L19; `Busy` when another connection holds
the library; `File(_)` when the folder can't be listed or a name's metadata can't be read; `Database(_)` for any other
SQLite result while reading. A missing database is `Database::Absent`, not `NotFound`. A file that exists but can't be
read is never reported as absent.

`inspect` never opens the database file except through SQLite (FR-023), and reads the three header values in one read
transaction with the runner's header read.

Documented: inspect before opening; the app serializes launch: nothing else, in any process or connection, writes to the library, checkpoints or recovers it, changes its journal format, or creates or removes its journal files during the call ([research R1](../research.md#r1-how-to-read-a-library-without-changing-any-file)). While this
process holds the library open, SQLite may record a read mark in the log's index
([research R4](../research.md#r4-a-connection-held-open-by-the-same-process)); the database, the log and the key check
never change, and the holder keeps its locks. A report is a snapshot.

## Creating

```rust
/// Creates a library at `path`, migrated to `step` of `set` before it appears, and returns it open and writable.
pub fn create(
    path: &Path,
    key: &DatabaseKey,
    app: &AppId,
    provider: Provider,
    set: &MigrationSet,
    step: u32,
) -> Result<Library, CreateError>;

impl MigrationSet {
    /// The last step the set knows; 0 for an empty set. For `create` with the whole set.
    pub fn last_step(&self) -> u32;
}

/// Why creating didn't return a library, and what this call left at the path.
#[derive(Debug)]
#[non_exhaustive]
pub enum CreateError {
    /// This call put no library file at the path; it may have left leftovers, which the next `create` removes. With
    /// `OpenError::AlreadyExists`, a library file was already there, and nothing was changed.
    NotCreated(OpenError),
    /// The set or step is invalid, or a step failed on the temporary database. This call put nothing at the path.
    Migration(StoreError),
    /// This call put the library at the path, at the creation step, without its key check. Open it; opening says the
    /// key check needs repair.
    PublishedWithoutKeyCheck(OpenError),
    /// This call put the library and its key check at the path. Open it.
    Published(OpenError),
}

impl CreateError {
    /// This call put a library at the path. `false` doesn't mean the path is empty: before creating again or reusing a
    /// saved key, inspect it (spec D2).
    pub fn published(&self) -> bool;
}
```

`CreateError` implements `Display` and `Error`; `Display` names the stage only. `source` is the `StoreError` for
`Migration`, which, like the runner's errors today, may carry SQLite's own error and its message; a category-only
error is out of scope (the rest of P10). Errors of the old `create` map as: `AlreadyExists` and every refusal before
the link → `NotCreated`. An error reading whether a library file is there, other than "not found", is
`NotCreated(OpenError::File(_))`; it is never taken as absence.

Documented: the app serializes creating at one path ([research R12](../research.md#r12-two-creations-at-one-path)).

Refused before any file is touched, as `Migration(StoreError::InvalidSet { .. })`: a set that fails `check`, a step of
0, or a step past the set's last.

## Moving an app

```rust
// 0.2.x
let mut library = kafkade_store::create(path, &key, &app, provider)?;
SET.migrate(&mut library)?;

// after
let library = kafkade_store::create(path, &key, &app, provider, &SET, SET.last_step())?;
```

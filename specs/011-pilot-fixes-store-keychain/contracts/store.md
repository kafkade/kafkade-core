# Contract: kafkade-store's interface after this feature

Everything not listed here keeps its signature and behaviour from `v0.3.0`. The values are described in the
[data model](../data-model.md). Messages and debug forms name states, steps, categories and code numbers only, never a
path, key, SQL text or content (FR-009).

## Opening reports the header (spec D1, R1)

```rust
#[derive(Debug)]
#[non_exhaustive]          // new: later fields don't break callers
pub struct Opened {
    pub library: Library,
    pub key_check: KeyCheckState,
    /// A journal was rolled back or recovered during this open.
    pub repaired: bool,
    /// New: the header, read in the same read transaction as the key proof, after any rollback, so it is the one the
    /// rollback restored and no connection wrote between them. Classify it with `header.standing(&set)`.
    pub header: Header,
}
```

`Header` and `Header::standing` are `v0.3.0`'s, shared with `inspect`.

The shared path for a hot rollback journal: inspect; on `Database::NeedsRepair(RepairReason::RollbackJournal)`, open
with `Repair::AllowIfKeyCheckMatches`; read `opened.header.standing(&SET)`; refuse by dropping `opened`, saying the
journal was rolled back when `opened.repaired`. Without a matching key check, opening rolls nothing back
(`OpenError::NeedsRepair`, row L14).

## SQLite failures (spec D3, R4)

```rust
/// A failure SQLite reported, as its extended result code and a category. Never SQL text or values.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct SqliteFailure { /* private: the extended code */ }

impl SqliteFailure {
    /// The failure with SQLite's extended result code `code`, for an app's own tests (kora P18). Added during T005.
    pub fn from_code(code: i32) -> SqliteFailure;
    /// SQLite's extended result code. A failure that didn't come from SQLite is `SQLITE_ERROR` (1).
    pub fn code(&self) -> i32;
    pub fn category(&self) -> ErrorCategory;
    /// The runner's own fixed reason, when it refused a step itself (plan Revision 1). Never SQL or anything read
    /// from a library.
    pub fn reason(&self) -> Option<&'static str>;
}
// Debug and Display: the category and the code, such as "out of space (13)", then ": " and the reason if any.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorCategory {
    /// The database or its folder can't be written.
    ReadOnly,
    /// The disk is full.
    OutOfSpace,
    /// The file is damaged or isn't a database.
    Damaged,
    /// Reading or writing the file failed.
    Io,
    /// Anything else.
    Other,
}
```

## The runner's errors (spec D2 and D3, R3)

```rust
/// One migration step, by its set, number and name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StepId {
    pub set: &'static str,
    pub step: u32,
    pub name: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]   // Clone, Copy, PartialEq and Eq are new: no rusqlite::Error inside
#[non_exhaustive]
pub enum StoreError {
    InvalidSet { reason: &'static str },  // unchanged
    AnotherSet,                           // unchanged
    Ahead { found: u32, known: u32 },     // unchanged
    UnmarkedNotEmpty,                     // unchanged
    UnmarkedNumbered { found: u32 },      // unchanged
    ReadOnly,                             // unchanged
    /// New: another connection held a lock past the lock wait. `at` names the step that couldn't finish, while it
    /// ran or committed; the database is as it was after the step before. `None` while taking the write lock, before
    /// any step started, and in `progress` (plan Revision 2).
    Busy { at: Option<StepId> },
    /// Changed: a step failed, for a reason other than busy. The database is as it was after the step before.
    StepFailed { at: StepId, cause: SqliteFailure },
    /// Changed: reading or writing failed outside a step, for a reason other than busy.
    Database(SqliteFailure),
}
```

- `impl std::error::Error for StoreError` has no `source()` any more: there is no SQLite error to point to.
- `impl From<rusqlite::Error> for StoreError` is removed from the public interface.
- `Display` keeps today's texts; `Busy` reads "the database is busy" or "migration set {set}: step {step} ({name}) is
  busy".

## Opening's and creating's SQLite failures (spec D3)

```rust
pub enum OpenError {
    // … every other variant unchanged
    /// Changed from `Database(i32)`.
    Database(SqliteFailure),
}
```

`CreateError` is unchanged; its `Migration(StoreError)` carries `StoreError::Busy` through (FR-007).

## The lease (spec D4, R5)

```rust
impl LibraryPaths {
    /// New: the lease's file, `<database file name>.lease`. Neither a library file nor a leftover.
    pub fn lease(&self) -> &Path;
}

/// A hold on a library's path, across processes on one device. Released when dropped, or when the process ends for
/// any reason.
#[derive(Debug)]
pub struct Lease { /* private: the open lease file */ }

impl Lease {
    /// Holds the library's path exclusively: for inspecting, creating, repairing and removing. Tries, then waits up
    /// to `wait`; zero tries once, and a wait too large to add to the clock is a year (found in review).
    pub fn exclusive(db: &Path, wait: Duration) -> Result<Lease, LeaseError>;
    /// Holds it shared with other shared holders: while the library is open. An exclusive holder waits for it.
    pub fn shared(db: &Path, wait: Duration) -> Result<Lease, LeaseError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LeaseError {
    /// Another holder kept it past `wait`.
    Busy,
    /// The lease's file couldn't be opened or created, such as when the folder is missing (`NotFound`). Nothing was
    /// created but, at most, the empty lease file.
    File(std::io::ErrorKind),
}
```

- Takes `db`, the same database path `inspect`, `create` and `open` take; `LibraryPaths::of` refuses a path without a
  file name as it does today.
- No key, no SQLite, no read of any library file (FR-016).
- `inspect`, `create` and `open` don't take or check a lease (D4). `Present` doesn't report the lease's file, `create`
  doesn't refuse it, and leftover cleanup never removes it (FR-014).
- One `Lease` per path per process: a second `Lease::exclusive` in the same process waits for the first, as another
  process would (R5).

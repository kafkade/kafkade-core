# Contract: the runner's interface

The first public interface of `kafkade-store`. Names may change in review; the behaviour may not without a new version.

```rust
pub struct Migration {
    pub step: u32,              // 1, 2, 3 …
    pub name: &'static str,     // for messages, such as "initial_schema"
    pub sql: &'static str,      // usually include_str!("migrations/V001__initial_schema.sql")
}

pub struct MigrationSet { /* private */ }

impl MigrationSet {
    /// A set's name never changes once released.
    pub const fn new(name: &'static str, steps: &'static [Migration]) -> Self;
    /// Refuses gaps, repeats, a first step other than 1, an empty name, and SQL containing NUL.
    pub fn check(&self) -> Result<(), StoreError>;
    /// How far a database has migrated, changing nothing.
    pub fn progress(&self, conn: &rusqlite::Connection) -> Result<Progress, StoreError>;
    /// Applies every missing step.
    pub fn migrate(&self, conn: &mut rusqlite::Connection) -> Result<Progress, StoreError>;
    /// Applies missing steps up to and including `step`.
    pub fn migrate_to(&self, conn: &mut rusqlite::Connection, step: u32) -> Result<Progress, StoreError>;
    /// Removed before `v0.2.0` by spec 006.
    /// For an unmarked database with tables: records that it is already at `step`.
    /// Used only to carry over a library made another way (D3). Inside the app's own
    /// transaction it joins it, so the app can drop its old history in the same transaction.
    pub fn adopt(&self, conn: &mut rusqlite::Connection, step: u32) -> Result<Progress, StoreError>;
    /// A fixed 64-bit fingerprint of each step's SQL, for the app's test (D2).
    pub fn fingerprints(&self) -> Vec<(u32, u64)>;
}

pub enum Progress {
    Empty,
    At { step: u32, last: u32 },          // step == last means current
}

#[non_exhaustive]
pub enum StoreError {
    InvalidSet { reason: &'static str },
    AnotherSet,
    Ahead { found: u32, known: u32 },
    UnmarkedNotEmpty,
    UnmarkedNumbered { found: u32 },
    NotAdoptable { reason: &'static str },   // removed before v0.2.0 by spec 006
    ReadOnly,
    StepFailed { set: &'static str, step: u32, name: &'static str, cause: rusqlite::Error },
    Database(rusqlite::Error),
}
```

## Rules

- Every function that changes anything first checks the set, and refuses before writing.
- `migrate` and `migrate_to` apply each step in its own immediate transaction, setting `user_version` in the same
  transaction. They read progress again after taking the lock.
- `migrate_to` with a step below the database's progress returns `Ahead`. It never undoes a step.
- (`adopt` and `NotAdoptable` were removed before `v0.2.0` by [spec 006](../../006-store-remove-adopt/spec.md). Every
  rule and test below that names `adopt` is kept as the record, and no longer applies to it.)
- `adopt` works only on an unmarked database with tables, and only to a step between 1 and the set's last. Otherwise it
  returns `NotAdoptable`, `AnotherSet` or `UnmarkedNumbered`.
- **`adopt` works inside a transaction the caller already holds.** If the connection is inside the caller's
  transaction, `adopt` checks and marks the file in a savepoint within it, and never commits or rolls back the
  caller's transaction. The caller should begin it with `BEGIN IMMEDIATE`, so it holds the write lock before `adopt`
  checks the file. The caller's commit keeps the mark together with anything else it changed, such as dropping an old
  history table, and the caller's rollback undoes both. With no transaction open, `adopt` uses its own immediate
  transaction.
- An empty file is marked in the same transaction as its first step, under the write lock. A second opener of another
  set then gets `AnotherSet`.
- Both header values are written as signed 32-bit numbers and read back as the same bits. SQLite stores an unsigned
  number above `i32::MAX` as 0.
- A step's SQL runs one statement at a time, and may return rows. A statement starting with `BEGIN`, `COMMIT`, `END`,
  `ROLLBACK`, `SAVEPOINT`, `RELEASE`, `ATTACH`, `DETACH`, `VACUUM` or `PRAGMA`, after any spaces, comments, empty
  statements or byte-order mark, fails the step before it runs, and so does a step that changes `application_id`. A
  failure at commit fails the step too. The word `PRAGMA` anywhere outside strings, quoted names and comments fails the
  step before anything is prepared, because SQLite applies some settings while preparing. None of fond's or toku's
  migrations uses any of these.
- `migrate`, `migrate_to` and `adopt` refuse a connection with `journal_mode` OFF, with `Database`, because a failed
  step couldn't be undone. They check the connection after setting the lock wait, so another opener's lock is waited
  for, not reported as busy.
- `migrate` and `migrate_to` on a connection already inside a transaction fail with `Database` before any change.
- Only the `main` database counts. Temporary objects and attached databases are ignored, even ones named like SQLite's
  own `pragma_*` functions.
- Apps migrate right after opening, before creating any temporary table. SQLite resolves a step's unqualified names to a
  temporary table first, so the step's changes would go there.
- If the app has set no lock wait, the runner uses 5 seconds. It always gives back the app's setting, even if a step
  changed it. An app with its own
  busy handler must use a timeout instead, because the runner can't see or restore a handler.
- `StoreError`'s messages name the set, step and step name. They never include SQL results or table contents.
- Nothing in the crate names an app, logs, or reads a key.

## Tests the crate itself must pass

1. Every row of the states table in the [data model](../data-model.md), on plain SQLite and on SQLCipher.
2. A failing step: the database is unchanged from the step before, and the error names the step.
3. Two connections migrating at once, each step applied once.
4. `check` refuses: a gap, a repeat, a first step of 2, a step 0, an empty name, SQL containing NUL.
5. `adopt` refuses an empty database, a marked one, and a step out of range, and joins the app's transaction.
6. A read-only connection is refused before any change.
7. The fingerprints are the same on every run and every platform, and change when one character of SQL changes.

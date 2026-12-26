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
    /// Refuses gaps, repeats, a first step other than 1, and an empty name.
    pub fn check(&self) -> Result<(), StoreError>;
    /// How far a database has migrated, changing nothing.
    pub fn progress(&self, conn: &rusqlite::Connection) -> Result<Progress, StoreError>;
    /// Applies every missing step.
    pub fn migrate(&self, conn: &mut rusqlite::Connection) -> Result<Progress, StoreError>;
    /// Applies missing steps up to and including `step`.
    pub fn migrate_to(&self, conn: &mut rusqlite::Connection, step: u32) -> Result<Progress, StoreError>;
    /// For an unmarked database with tables: records that it is already at `step`.
    /// Used only to carry over a library made another way (D3).
    pub fn adopt(&self, conn: &mut rusqlite::Connection, step: u32) -> Result<Progress, StoreError>;
    /// A fixed 64-bit fingerprint of each step's SQL, for the app's test (D2).
    pub fn fingerprints(&self) -> Vec<(u32, u64)>;
}

pub enum Progress {
    Empty,
    At { step: u32, last: u32 },          // step == last means current
}

pub enum StoreError {
    InvalidSet { reason: &'static str },
    AnotherSet,
    Ahead { found: u32, known: u32 },
    UnmarkedNotEmpty,
    UnmarkedNumbered { found: u32 },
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
- `adopt` works only on an unmarked database with tables, and only to a step between 1 and the set's last.
- `StoreError`'s messages name the set, step and step name. They never include SQL results or table contents.
- Nothing in the crate names an app, logs, or reads a key.

## Tests the crate itself must pass

1. Every row of the states table in the [data model](../data-model.md), on plain SQLite and on SQLCipher.
2. A failing step: the database is unchanged from the step before, and the error names the step.
3. Two connections migrating at once, each step applied once.
4. `check` refuses: a gap, a repeat, a first step of 2, a step 0, an empty name.
5. `adopt` refuses an empty database, a marked one, and a step out of range.
6. A read-only connection is refused before any change.
7. The fingerprints are the same on every run and every platform, and change when one character of SQL changes.

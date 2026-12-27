# Contract: kafkade-store's opening interface

The interface apps use. Names may still change during implementation if review finds a clearer one; behaviour may
not change without a revision to the plan. Everything here is in addition to the migration runner, which is
unchanged.

## Building it

| Cargo feature | Who turns it on | Effect |
| --- | --- | --- |
| `sqlcipher` | An app that builds SQLite as SQLCipher, together with its own `rusqlite` SQLCipher feature | Compiles the call that gives SQLCipher the key (P2). Turned on without a SQLCipher build, the app fails to compile |
| (none) | Apps that don't encrypt, and this crate's plain tests | `create` and `open` always refuse with `UnsafeEngine::KeySupportNotBuilt` or `NotSqlcipher`, touching no file |
| `sqlcipher-tests` | This repository's CI only | `sqlcipher` plus bundled SQLCipher with vendored OpenSSL |

## Types

```rust
/// The crypto provider the app built SQLCipher with. The app names it; anything else is refused (D2).
pub enum Provider { CommonCrypto, OpenSsl, LibTomCrypt }

/// Whether `open` may repair a journal (FR-017). Repair happens only if the key check also matches (D4).
pub enum Repair { Refuse, AllowIfKeyCheckMatches }

/// An open, writable library. Derefs to the `rusqlite::Connection`, ready for the migration runner.
pub struct Library { /* the connection; the path; no key */ }

/// A successful open.
pub struct Opened {
    pub library: Library,
    pub key_check: KeyCheckState,
    /// A journal was repaired during this open.
    pub repaired: bool,
}

pub enum KeyCheckState {
    Matches,
    /// Missing, unreadable, or made from another key. `Library::repair_key_check` may fix it.
    NeedsRepair,
    /// A newer version than this build knows. Kept and left alone; it can't be repaired.
    Unsupported,
}
```

## Functions

```rust
pub fn create(path: &Path, key: &DatabaseKey, app: &AppId, provider: Provider) -> Result<Library, OpenError>;
pub fn open(path: &Path, key: &DatabaseKey, app: &AppId, provider: Provider, repair: Repair)
    -> Result<Opened, OpenError>;

impl Library {
    /// Writes a new key check from `key`, after proving again that `key` opens the database (FR-018).
    pub fn repair_key_check(&self, key: &DatabaseKey, app: &AppId) -> Result<(), OpenError>;
    pub fn into_connection(self) -> rusqlite::Connection;
}
```

`DatabaseKey` and `AppId` are `kafkade-crypt`'s types. `path` is the database file; the key check and journal files
are found from it ([data model](../data-model.md#the-librarys-files)).

## Errors

`OpenError` is `#[non_exhaustive]`. Its text names the result only: never the path, the key, the key check's bytes
or content (FR-005). Each variant maps to refusal rows in [refusal-rows.md](refusal-rows.md).

| Variant | Meaning | Rows |
| --- | --- | --- |
| `UnsafeEngine(reason)` | `NotSqlcipher`, `TooOld`, `WrongProvider` or `KeySupportNotBuilt`. No file was touched | L1 to L3 |
| `NotFound` | No database at the path. Nothing was created | L4 |
| `NotEncrypted` | Empty, or an unencrypted SQLite database. Unchanged | L5, L6 |
| `ProbablyWrongKey` | Doesn't open, and the key check doesn't match | L7 |
| `ProbablyDamaged` | Doesn't open, though the key check matches. Keep the library | L8 |
| `WrongKeyOrDamaged` | Doesn't open, and the key check is missing, unreadable or newer | L9 |
| `NeedsRepair` | A rollback journal must be rolled back, or a log's index rebuilt, before reading. Unchanged | L12, L14 |
| `Busy` | Another connection holds the library | L15 |
| `AlreadyExists` | `create` found the database, a journal file or a key check | L16 |
| `KeyCheckNewer` | `repair_key_check` refused: the key check is a newer version | L17 |
| `KeyCheckFine` | `repair_key_check` refused: the key check already matches | L18 |
| `CantWrite` | The read-only check passed, but the library can't be opened for writing | |
| `File(std::io::ErrorKind)` | A file operation failed, with its kind only | |
| `Database(i32)` | Any other SQLite result, as its extended code only | |

No variant, and no combination of them, leads the package to create, reset, replace or delete a library (FR-006).

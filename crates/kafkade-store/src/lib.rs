//! Shared storage for the kafkade apps: inspecting, creating and safely opening an encrypted
//! library, and a runner for an app's migrations.
//!
//! # Opening
//!
//! A library is a SQLCipher 4 database with a raw 32-byte key, and a key check beside it named
//! after the database with `.kchk` added
//! ([vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#local-library)).
//! The database, its `-journal`, `-wal` and `-shm`, and the key check are the library's files,
//! named by [`LibraryPaths`]. [`inspect`] reports what is at a path; [`create`] makes a library;
//! [`open`] opens one and never creates anything. All three refuse, before touching any file,
//! unless the linked SQLite is SQLCipher, at least 4.21.0, and using the crypto provider the app
//! names. `open` checks read-only first, gives SQLCipher the key through its key call rather than
//! SQL text, reads page 1, and compares the key check; only then does it open for writing. Every
//! result other than [`Opened`] leaves the files as they were, and no result creates, resets or
//! replaces a library. None of them opens the database file except through SQLite, so a
//! connection the app already holds keeps its locks.
//!
//! Inspecting and opening rely on the app serializing its launch: nothing else, in any process or
//! connection, writes to the library, checkpoints or recovers it, changes its journal format, or
//! creates or removes its journal files during the call. The app creates at one path one at a
//! time.
//!
//! SQLCipher doesn't encrypt SQLite's temporary storage: temporary tables and indexes, sorts and
//! statement journals. So every connection these functions open keeps it in memory, and they
//! refuse database code that can't, as [`UnsafeEngine::TemporaryFiles`]. The app must not change
//! `temp_store` on a library's connection, and any other connection it opens to the library
//! itself must run `PRAGMA temp_store = MEMORY` before it reads anything. The migration runner
//! doesn't check this.
//!
//! An app that encrypts turns on this crate's `sqlcipher` feature together with its own
//! `rusqlite` SQLCipher feature. Without it, `inspect`, `create` and `open` always refuse.
//!
//! # Inspecting
//!
//! [`inspect`] creates, changes and removes nothing: with no connection to the library open in
//! the app's process, every file stays as it was. Its [`Inspection`] says which library files and
//! leftovers are [`Present`], the key check's state, and the [`Database`]'s: absent, not a file,
//! not encrypted, doesn't open, needs repair, or readable, with its [`Header`] and its
//! [`Standing`] against a migration set. A report is a snapshot.
//!
//! # Creating
//!
//! [`create`] takes the app's migration set and a creation step, usually
//! [`MigrationSet::last_step`]. It builds and migrates the database under a temporary name, and
//! only then puts it at the path, followed by its key check: a library at the path has always
//! reached its creation step. A [`CreateError`] says what the call left there.
//!
//! An app may save a new key before creating, so a library never exists without it. If creating
//! stops, it may reuse that key for the next attempt **exactly when an inspection made after the
//! failed attempt finds none of the library's files** ([`Present::any_library_file`] is
//! `false`); leftovers don't count, and a `CreateError` alone never decides it. Otherwise it opens
//! or refuses, and never creates. Whether a saved key could belong to a library somewhere else,
//! such as one restored from a backup or synced, is the app's rule.
//!
//! # Launching
//!
//! ```no_run
//! use kafkade_crypt::{AppId, DatabaseKey};
//! use kafkade_store::{Database, Library, Migration, MigrationSet, Provider, Repair};
//!
//! static STEPS: &[Migration] = &[Migration {
//!     step: 1,
//!     name: "initial_schema",
//!     sql: "CREATE TABLE widget (id INTEGER PRIMARY KEY, name TEXT NOT NULL);",
//! }];
//! static SET: MigrationSet = MigrationSet::new("example-widgets", STEPS);
//!
//! # fn launch(key: &DatabaseKey) -> Result<Library, Box<dyn std::error::Error>> {
//! let app = AppId::new("example-app").expect("a valid id");
//! let path = std::path::Path::new("library.db");
//! let provider = Provider::CommonCrypto;
//! let found = kafkade_store::inspect(path, key, &app, provider)?;
//! let library = match found.database {
//!     // Nothing of a library is here: create one, already migrated.
//!     Database::Absent if !found.present.any_library_file() => {
//!         kafkade_store::create(path, key, &app, provider, &SET, SET.last_step())?
//!     }
//!     // A library is here: open it, repairing a journal if its key check agrees, and migrate.
//!     Database::Readable(_) | Database::NeedsRepair(_) => {
//!         let opened = kafkade_store::open(path, key, &app, provider, Repair::AllowIfKeyCheckMatches)?;
//!         let mut library = opened.library;
//!         SET.migrate(&mut library)?;
//!         library
//!     }
//!     // Anything else is refused: never create over what is there.
//!     _ => return Err("the library can't be opened".into()),
//! };
//! # Ok(library) }
//! ```
//!
//! # Migrations
//!
//! A runner applies an app's numbered SQL migrations to a database the app has already opened
//! and unlocked, such as a [`Library`]. Each step runs as one all-or-nothing
//! transaction. Progress lives in the database's own header: `user_version` holds the last step
//! applied, and `application_id` marks which migration set the file belongs to, so no extra
//! table is added.
//!
//! The runner never opens or creates a file, never sees a key, and never logs. Its errors name
//! the set, step and step name, never the database's contents.
//!
//! Migrate right after opening, before creating any temporary table: SQLite sends a step's
//! changes to a temporary table that has the same name as one the step uses. An app with its
//! own busy handler should use a timeout instead, because the runner can't restore a handler.
//!
//! ```no_run
//! use kafkade_store::{Migration, MigrationSet};
//!
//! static STEPS: &[Migration] = &[Migration {
//!     step: 1,
//!     name: "initial_schema",
//!     sql: "CREATE TABLE widget (id INTEGER PRIMARY KEY, name TEXT NOT NULL);",
//! }];
//! static SET: MigrationSet = MigrationSet::new("example-widgets", STEPS);
//!
//! # fn run(conn: &mut rusqlite::Connection) -> Result<(), kafkade_store::StoreError> {
//! SET.migrate(conn)?;
//! # Ok(()) }
//! ```

#![deny(unsafe_code)]

mod create;
mod engine;
mod error;
mod files;
mod inspect;
mod key;
mod open;
mod outcome;
mod runner;
mod set;

pub use create::create;
pub use error::StoreError;
pub use files::{CREATING, Leftover, LibraryPaths, WRITING_KEY_CHECK};
pub use inspect::{Database, Header, Inspection, Present, inspect};
pub use open::open;
pub use outcome::{
    CreateError, ErrorCategory, JournalFormat, KeyCheckState, Library, OpenError, Opened, Provider,
    Repair, RepairReason, SqliteFailure, UnsafeEngine,
};
pub use runner::{Progress, Standing};
pub use set::{Migration, MigrationSet};

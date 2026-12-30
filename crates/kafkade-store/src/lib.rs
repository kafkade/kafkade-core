//! Shared storage for the kafkade apps: safe opening of an encrypted library, and a runner for
//! an app's migrations.
//!
//! # Opening
//!
//! A library is a SQLCipher 4 database with a raw 32-byte key, and a key check beside it named
//! after the database with `.kchk` added
//! ([vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#local-library)).
//! [`create`] makes one; [`open`] opens one and never creates anything. Both refuse, before
//! touching any file, unless the linked SQLite is SQLCipher, at least 4.21.0, and using the
//! crypto provider the app names. `open` checks read-only first, gives SQLCipher the key through
//! its key call rather than SQL text, reads page 1, and compares the key check; only then does it
//! open for writing. Every result other than [`Opened`] leaves the files as they were, and no
//! result creates, resets or replaces a library.
//!
//! SQLCipher doesn't encrypt SQLite's temporary storage: temporary tables and indexes, sorts and
//! statement journals. So every connection these functions open keeps it in memory, and they
//! refuse database code that can't, as [`UnsafeEngine::TemporaryFiles`]. The app must not change
//! `temp_store` on a library's connection, and any other connection it opens to the library
//! itself must run `PRAGMA temp_store = MEMORY` before it reads anything. The migration runner
//! doesn't check this.
//!
//! An app that encrypts turns on this crate's `sqlcipher` feature together with its own
//! `rusqlite` SQLCipher feature. Without it, `create` and `open` always refuse.
//!
//! ```no_run
//! use kafkade_crypt::{AppId, DatabaseKey};
//! use kafkade_store::{OpenError, Provider, Repair};
//!
//! # fn run(key: &DatabaseKey) -> Result<(), OpenError> {
//! let app = AppId::new("example-app").expect("a valid id");
//! let path = std::path::Path::new("library.db");
//! let opened = kafkade_store::open(path, key, &app, Provider::CommonCrypto, Repair::Refuse)?;
//! let mut library = opened.library;
//! # let _ = &mut library;
//! # Ok(()) }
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
    CreateError, JournalFormat, KeyCheckState, Library, OpenError, Opened, Provider, Repair,
    RepairReason, UnsafeEngine,
};
pub use runner::{Progress, Standing};
pub use set::{Migration, MigrationSet};

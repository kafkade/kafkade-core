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
//! time. The [lease](#lease) is how it serializes.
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
//! An app whose library needs rows from the start, such as a device's identity, creates it with
//! [`create_with`]: after the migrations, the app's step writes them in one transaction, and the
//! library appears only once they are committed, so the app needs no marker of its own for them.
//! A step that fails gives back its own failure, in [`CreateWithError::FirstRows`], and nothing
//! appears. A step that ends the transaction, or changes the marks, temporary storage or key, is
//! refused with [`CreateError::FirstRowsRefused`].
//!
//! ```no_run
//! # fn made_up(path: &std::path::Path, key: &kafkade_crypt::DatabaseKey, app: &kafkade_crypt::AppId,
//! #     set: &kafkade_store::MigrationSet) -> Result<(), Box<dyn std::error::Error>> {
//! let library = kafkade_store::create_with(
//!     path, key, app, kafkade_store::Provider::OpenSsl, set, set.last_step(),
//!     |tx| {
//!         tx.execute("INSERT INTO device (id, name) VALUES (?1, ?2)", (1, "made-up"))?;
//!         Ok::<(), rusqlite::Error>(())
//!     },
//! )?;
//! # drop(library);
//! # Ok(())
//! # }
//! ```
//!
//! An app may save a new key before creating, so a library never exists without it. If creating
//! stops, it may reuse that key for the next attempt **exactly when an inspection made after the
//! failed attempt finds none of the library's files** ([`Present::any_library_file`] is
//! `false`); leftovers don't count, and a `CreateError` alone never decides it. Otherwise it opens
//! or refuses, and never creates. Whether a saved key could belong to a library somewhere else,
//! such as one restored from a backup or synced, is the app's rule.
//!
//! # Names
//!
//! The store's names beside a library are a closed list: the five library files, the two kinds
//! of leftover ([`Leftover`]), and the lease's file. Every other name in the folder is the app's
//! (vault format, "Names beside a library"). [`LibraryPaths::kind`] says what one name is,
//! compared as bytes, and [`folder`] sorts every name in the folder at once, for an app that
//! removes a library or cleans up after a stop. [`present`] reports which library files and
//! leftovers are there without the key and without opening any file, so a Protected app can
//! check before it unlocks; it gives the same answer as [`inspect`].
//!
//! # Lease
//!
//! A [`Lease`] holds a library's path across processes on one device, through the system's lock
//! on the lease's file, `.lease` added to the database's name. The app holds it exclusively
//! ([`Lease::exclusive`]) while it inspects, creates, repairs or removes the library, and shared
//! ([`Lease::shared`]) while the library is open. Taking it waits up to the limit the app gives,
//! then reports [`LeaseError::Busy`]; a process that stops for any reason lets go of it. It needs
//! no key and reads no library file, so a Protected app holds it before unlocking. The lease's
//! file is neither a library file nor a leftover, and only [`remove`] removes it. Nothing else
//! may, nor the library's folder, while another process may hold the lease. File locks don't hold
//! across devices, so the lease doesn't either.
//!
//! # Removing
//!
//! [`remove`] removes a library under its lease held exclusively, which it takes and lets go of:
//! the database first, then its journal files and key check, then the leftovers, and last the
//! lease's file; with [`FolderChoice::RemoveIfEmpty`], then the folder, only if nothing else is in
//! it (vault format, "Removing", rows L39 to L45). A stop at any point leaves no library that
//! opens; while a library file remains, creating is refused, and removing again finishes. It never
//! removes another name, never follows a link, and needs no key. Before calling it, the app closes
//! its own connections to the library and removes its own files beside it, by exact name, under
//! the same lease.
//!
//! ```no_run
//! # use std::path::Path;
//! # use std::time::Duration;
//! use kafkade_store::{FolderChoice, Lease, remove};
//!
//! # fn reset(db: &Path) -> Result<(), Box<dyn std::error::Error>> {
//! let lease = Lease::exclusive(db, Duration::from_secs(5))?;
//! // Close this process's connections to the library, and remove the app's own files beside it.
//! let removed = remove(lease, FolderChoice::RemoveIfEmpty)?;
//! if removed.library {
//!     // The library was there, and is gone.
//! }
//! # Ok(()) }
//! ```
//!
//! # Opening after a rollback
//!
//! [`Opened::header`] is read in the same read transaction as the key's proof, after any repair,
//! so it is the header a rollback restored, and no other connection wrote in between. When
//! inspecting reports [`Database::NeedsRepair`] with [`RepairReason::RollbackJournal`], the app
//! can't tell from the inspection whether it accepts the library. It opens with
//! [`Repair::AllowIfKeyCheckMatches`], classifies `opened.header` with [`Header::standing`], and
//! refuses by dropping the library. The rollback is then the only change, and
//! [`Opened::repaired`] says it was made: the library reads as its last commit, though its bytes
//! differ (vault format, row L29). With a key check that doesn't match, nothing is rolled back.
//! A test that checks such a refusal compares the library through SQLite, its header, schema and
//! rows, never byte for byte: the rollback writes its pages with new IVs (spec 012, O20).
//!
//! # Launching
//!
//! ```no_run
//! use kafkade_crypt::{AppId, DatabaseKey};
//! use kafkade_store::{Database, Lease, Library, Migration, MigrationSet, Provider, Repair, Standing};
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
//! // Nothing else decides about this library until the lease is dropped.
//! let lease = Lease::exclusive(path, std::time::Duration::from_secs(5))?;
//! let found = kafkade_store::inspect(path, key, &app, provider)?;
//! let library = match found.database {
//!     // Nothing of a library is here: create one, already migrated.
//!     Database::Absent if !found.present.any_library_file() => {
//!         kafkade_store::create(path, key, &app, provider, &SET, SET.last_step())?
//!     }
//!     // A library is here: open it, repairing a journal if its key check agrees, check where it
//!     // stands, and migrate.
//!     Database::Readable(_) | Database::NeedsRepair(_) => {
//!         let opened = kafkade_store::open(path, key, &app, provider, Repair::AllowIfKeyCheckMatches)?;
//!         match opened.header.standing(&SET)? {
//!             Standing::NotStarted | Standing::PartWay { .. } | Standing::Complete { .. } => {}
//!             // Newer, or not this app's: refuse. A rollback, if `opened.repaired`, is the only change.
//!             _ => return Err("the library isn't this app's, or is newer".into()),
//!         }
//!         let mut library = opened.library;
//!         SET.migrate(&mut library)?;
//!         library
//!     }
//!     // Anything else is refused: never create over what is there.
//!     _ => return Err("the library can't be opened".into()),
//! };
//! drop(lease);
//! // While the library is open, the app holds the lease shared, so no other process removes it.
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
mod lease;
mod open;
mod outcome;
mod remove;
mod runner;
mod set;

pub use create::{create, create_with};
pub use error::{StepId, StoreError};
pub use files::{
    CREATING, FolderContents, Leftover, LibraryPaths, NameKind, WRITING_KEY_CHECK, folder,
};
pub use inspect::{Database, Header, Inspection, Present, inspect, present};
pub use lease::{Lease, LeaseError};
pub use open::open;
pub use outcome::{
    CreateError, CreateWithError, ErrorCategory, FirstRowsChange, JournalFormat, KeyCheckState,
    Library, OpenError, Opened, Provider, Repair, RepairReason, SqliteFailure, UnsafeEngine,
};
pub use remove::{
    FolderChoice, FolderOutcome, LeaseFile, RemoveError, Removed, RemovedName, remove,
};
pub use runner::{Progress, Standing};
pub use set::{Migration, MigrationSet};
